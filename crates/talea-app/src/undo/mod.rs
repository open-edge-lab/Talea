//! Annulla: come tornare a prima delle ultime modifiche.
//!
//! Vale per quelle fatte da questo processo, finché resta acceso. Ogni passo ricorda com'era il
//! repository prima e dopo: se nel frattempo è cambiato qualcosa proprio lì, non si torna indietro.

mod heads;
mod inverse;
mod journal;
mod label;
mod remotes;

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, ErrorCode, OperationError, WorkTreeStatus};
use talea_git::{
    Arrival, Clearing, HeadMover, Rewrite, Stamps, clear_files, find_overwritten_after,
    read_status, restore_stage, save_stage,
};

pub use self::inverse::Inverse;
pub use self::journal::{Moment, UndoJournal, UndoStep};
pub use self::label::{UndoLabel, short};
pub use self::remotes::RemoteInverse;
use crate::changes::{
    ChangeTurn, ChangedFiles, LocalWork, OtherRules, Parked, Plan, Reason, Scope, WorkReturn,
    attempt, choose, forget_choice, keep_unregistered_among, parse_all,
};

/// Modifica annullata.
#[derive(Debug)]
pub struct Undone {
    pub step: UndoStep,
    /// Vero se ciò che l'utente aveva scritto per risolvere dei conflitti è ora in uno stash.
    pub are_choices_stashed: bool,
}

/// Annulla l'ultima modifica e la restituisce. `expected` è quella che l'utente vede: con un doppio clic la
/// seconda richiesta riguarderebbe un'altra, che non ha chiesto di annullare.
///
/// Se non è possibile non cambia nulla, e il passo resta: l'ostacolo può essere un file nuovo, o un branch
/// su cui basta tornare.
pub async fn undo_last(turn: &ChangeTurn, expected: u64) -> Result<Undone, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let last = turn.journal().last(git, layout).await?;
    let step = last.ok_or_else(|| {
        OperationError::new(ErrorCode::NothingToUndo, "there is no change to undo")
    })?;
    if turn.journal().next(git, layout).await?.is_none() {
        return Err(OperationError::new(
            ErrorCode::OperationPaused,
            "the paused operation must be completed or abandoned first",
        ));
    }
    if step.id != expected {
        return Err(OperationError::new(
            ErrorCode::UndoNotPossible,
            "the last change is no longer the one to undo",
        ));
    }
    let status = read_status(git, layout).await?;
    let work = step.actions.iter().find_map(Inverse::work);
    // Prima di guardare se sono come li ha lasciati l'operazione: ciò che l'utente salva dopo si nota.
    let rewritten = parse_all(work.into_iter().flat_map(WorkReturn::files))?;
    let seen = Stamps::of(layout, &rewritten);
    // Prima si controlla tutto, poi si comincia: fermarsi a metà sarebbe peggio che non partire.
    for action in &step.actions {
        if !action.is_possible(turn, &status.head).await? {
            return Err(OperationError::new(
                ErrorCode::UndoNotPossible,
                format!("the repository changed after {:?}", step.label),
            ));
        }
    }
    let are_choices_stashed = work.is_some_and(WorkReturn::holds_choices);
    run(turn, &step.actions, status, seen).await?;
    turn.journal().remove_last();
    for path in step.actions.iter().filter_map(Inverse::conflict) {
        forget_choice(turn, path);
    }
    Ok(Undone {
        step,
        are_choices_stashed,
    })
}

/// Esegue le azioni nell'ordine. Se una non riesce, per esempio perché un altro programma tiene aperto un
/// file, rimette tutto com'era prima di cominciare.
async fn run(
    turn: &ChangeTurn,
    actions: &[Inverse],
    status: WorkTreeStatus,
    seen: Stamps,
) -> Result<(), OperationError> {
    let work = actions.iter().find_map(Inverse::work);
    if actions.iter().all(|action| action.arrival().is_none()) {
        return run_in_place(turn, actions, work, &status).await;
    }
    if !status.conflicted.is_empty() {
        let detail = "some files are still in conflict";
        return Err(OperationError::new(ErrorCode::UndoBlocked, detail));
    }
    // Le modifiche che vengono da quelle di allora lasciano il posto. Le altre restano dove sono, e se sono d'intralcio
    // git si rifiuta.
    let derived = match work {
        Some(work) => choose(work.derived(&status))?,
        None => None,
    };
    let leaving = Leaving {
        files: derived,
        seen,
        holds_choices: work.is_some_and(WorkReturn::holds_choices),
    };
    // In un'allocazione a sé: è grande.
    Box::pin(go_back_through(turn, actions, status, leaving)).await
}

/// File che lasciano il posto a quelli di prima.
#[derive(Debug)]
pub struct Leaving {
    pub files: Option<ChosenFiles>,
    /// Quando erano stati scritti, prima di guardare che cosa contengono.
    pub seen: Stamps,
    /// Vero se fra loro c'è qualcosa che ha scritto l'utente.
    pub holds_choices: bool,
}

/// Esegue delle azioni che cambiano commit. I file che lasciano il posto fino alla fine restano in uno stash, e se
/// Talea si chiude a metà si ritrovano. Ci restano anche dopo, se l'utente ci aveva scritto.
pub async fn go_back_through(
    turn: &ChangeTurn,
    actions: &[Inverse],
    status: WorkTreeStatus,
    leaving: Leaving,
) -> Result<(), OperationError> {
    let Leaving {
        files: derived,
        seen,
        holds_choices,
    } = leaving;
    let arrivals: Vec<_> = actions.iter().filter_map(Inverse::arrival).collect();
    refuse_overwriting(turn, &arrivals, derived.as_ref()).await?;
    if let Some(files) = &derived {
        keep_unregistered_among(turn, files, None).await?;
    }
    let reason = Reason::undoing(holds_choices);
    let aside = Parked::put_aside(turn, &status, derived.clone(), Some(reason)).await?;
    let known = status.head.clone();
    let status = match &aside {
        Some(_) => read_status(turn.git().reader(), turn.layout()).await?,
        None => status,
    };
    let is_newer = aside.as_ref().is_some_and(|it| !it.is_as_seen(&seen));
    if status.head != known || is_newer {
        if let Some(aside) = aside {
            aside.give_back(turn).await?;
        }
        let detail =
            "a commit was created, or a file was saved, in the meantime: it would be left behind";
        return Err(OperationError::new(ErrorCode::FilesChanged, detail));
    }
    let work = async {
        let mut rewrite = Rewrite::Done;
        for action in actions {
            let rules = match action.arrival().and_then(|arrival| arrival.commit()) {
                Some(to) => read_other_rules(turn, &status, &to, derived.as_ref()).await,
                None => None,
            };
            let done = action.apply(turn).await?;
            if done != Rewrite::Done {
                rewrite = done;
            }
            // Subito: le modifiche che tornano dopo si confrontano con ciò che trovano.
            if let Some(rules) = rules
                && let Err(error) = rules.leave(turn).await
            {
                // Il contenuto è comunque quello che git conosce.
                tracing::warn!(%error, "some files are written with the rules of another commit");
            }
        }
        Ok::<_, OperationError>(rewrite)
    };
    let rewritten = actions.iter().filter_map(Inverse::work);
    let rewritten = choose(rewritten.flat_map(WorkReturn::files))?;
    let plan = Plan {
        arrivals: &arrivals,
        rewritten: rewritten.as_ref(),
        mover: if actions.iter().any(Inverse::moves_branch) {
            &HeadMover::Reset
        } else {
            &HeadMover::Switch
        },
    };
    let done = attempt(turn, &status, plan, work).await;
    if done.is_err()
        && let Some(work) = actions.iter().find_map(Inverse::work)
        && let Err(error) = clear_half_written(turn, work, &status).await
    {
        // Le modifiche di adesso, se non trovano posto, restano nello stash.
        tracing::warn!(%error, "some files of a failed undo are still there");
    }
    match (done, aside) {
        (Ok(_), Some(aside)) => {
            aside.leave_only_choices(turn, holds_choices).await;
            Ok(())
        }
        (Err(error), Some(aside)) => {
            aside.give_back(turn).await?;
            Err(error)
        }
        (done, None) => done.map(drop),
    }
}

/// I file che resterebbero scritti con le regole del commit che si lascia. Se non si riesce a saperlo si torna indietro
/// lo stesso: il contenuto è comunque quello che git conosce.
async fn read_other_rules(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    to: &str,
    cleared: Option<&ChosenFiles>,
) -> Option<OtherRules> {
    let rules = OtherRules::read(turn, status, CommitId::parse(to)?, cleared).await;
    rules.unwrap_or_else(|error| {
        tracing::warn!(%error, "the files written with the rules of another commit are unknown");
        None
    })
}

/// Toglie le modifiche di allora che un ritorno non riuscito ha fatto in tempo a rimettere: occuperebbero il
/// posto di quelle di adesso.
async fn clear_half_written(
    turn: &ChangeTurn,
    work: &WorkReturn,
    before: &WorkTreeStatus,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let seen = Stamps::of(layout, &parse_all(work.files())?);
    let now = read_status(git.reader(), layout).await?;
    let known = ChangedFiles::of(before).all();
    let changed = work.derived(&now);
    let mut written = work.already_back(turn).await?;
    written.retain(|path| changed.contains(path.as_str()) && !known.contains(path.as_str()));
    if let Ok(written) = ChosenFiles::try_from(written) {
        clear_files(git, layout, &written, &seen, Clearing::WhatIsPossible).await?;
    }
    Ok(())
}

/// Come [`run`], per i ritorni che non cambiano commit: riscrivono solo alcuni file.
async fn run_in_place(
    turn: &ChangeTurn,
    actions: &[Inverse],
    work: Option<&WorkReturn>,
    status: &WorkTreeStatus,
) -> Result<(), OperationError> {
    let rewritten = work.into_iter().flat_map(WorkReturn::files);
    let now = match choose(rewritten)? {
        Some(files) => Some(LocalWork::keep(turn, files, Scope::FilesAndStage(status)).await?),
        None => None,
    };
    let has_stage = |action: &Inverse| matches!(action, Inverse::RestoreStage { .. });
    let stage = if actions.iter().any(has_stage) {
        Some(save_stage(turn.git(), turn.layout()).await?)
    } else {
        None
    };
    for action in actions {
        if let Err(error) = action.apply(turn).await {
            if let Some(stage) = stage
                && let Err(problem) = restore_stage(turn.git(), turn.layout(), stage).await
            {
                tracing::error!(%problem, "a failed undo left the stage half way");
            }
            if let Some(now) = &now {
                now.try_to_put_back(turn).await;
            }
            return Err(error);
        }
    }
    Ok(())
}

/// Rifiuta un ritorno che sovrascriverebbe dei file che nessun commit contiene: nessuno potrebbe
/// restituirli. Tranne quelli che lasciano il posto.
async fn refuse_overwriting(
    turn: &ChangeTurn,
    arrivals: &[Arrival],
    derived: Option<&ChosenFiles>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let derived: BTreeSet<_> = derived.iter().flat_map(|files| files.names()).collect();
    let found = find_overwritten_after(git, layout, arrivals, &derived).await?;
    if found.is_empty() {
        return Ok(());
    }
    let detail = format!("these files would be overwritten: {}", found.join(", "));
    Err(OperationError::new(ErrorCode::UndoBlocked, detail))
}
