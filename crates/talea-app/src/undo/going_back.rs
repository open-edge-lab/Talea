//! Un ritorno che cambia commit: i file di adesso lasciano il posto a quelli di prima.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, ErrorCode, OperationError, WorkTreeStatus};
use talea_git::{
    Arrival, Clearing, HeadMover, Rewrite, Stamps, clear_files, find_overwritten_after, read_status,
};

use super::Inverse;
use crate::changes::{
    ChangeTurn, ChangedFiles, Fate, OtherRules, Parked, Plan, Reason, WorkReturn, attempt, choose,
    parse_all, telling_of_copies,
};

/// File che lasciano il posto a quelli di prima.
#[derive(Debug)]
pub struct Leaving {
    pub files: Option<ChosenFiles>,
    /// Quando erano stati scritti, prima di guardare che cosa contengono.
    pub seen: Stamps,
    /// Vero se fra loro c'è qualcosa che ha scritto l'utente.
    pub holds_choices: bool,
}

/// Si è tornati indietro.
#[derive(Debug)]
#[must_use]
pub struct WentBack {
    /// Perché un nome è rimasto dov'era: un branch che si era spostato insieme, o quello da eliminare.
    pub left_name: Option<OperationError>,
}

/// Esegue delle azioni che cambiano commit. I file che lasciano il posto fino alla fine restano in uno stash, e se
/// Talea si chiude a metà si ritrovano. Ci restano anche dopo, se l'utente ci aveva scritto.
pub async fn go_back_through(
    turn: &ChangeTurn,
    actions: &[Inverse],
    status: WorkTreeStatus,
    leaving: Leaving,
) -> Result<WentBack, OperationError> {
    // Git può rispondere di sì anche se non ha sostituito un file che un altro programma tiene aperto. Uno stash e un
    // branch eliminati prima di accorgersene non li rimetterebbe nessuno.
    let (last, first): (Vec<_>, Vec<_>) = actions.iter().partition(|action| action.is_final());
    // In un'allocazione a sé: è grande.
    let replacing = Box::pin(replace_with_before(turn, &first, status, leaving));
    telling_of_copies(turn, replacing).await?;
    Ok(finish(turn, &last).await)
}

/// Si è già tornati indietro: qui non si tocca più nessun file, e non c'è nulla da rimediare. Se un nome non può
/// cambiare, annullando di nuovo si riprende da lì.
async fn finish(turn: &ChangeTurn, actions: &[&Inverse]) -> WentBack {
    let mut left_name = None;
    for action in actions {
        if matches!(action.is_overtaken(turn).await, Ok(true)) {
            tracing::info!("a branch that had moved too has gone elsewhere: it stays there");
            continue;
        }
        match action.apply(turn).await {
            Err(error) if action.is_about_a_name() => left_name = left_name.or(Some(error)),
            Err(error) => {
                tracing::warn!(%error, "the local changes are back, but also in a stash");
            }
            Ok(_) => {}
        }
    }
    WentBack { left_name }
}

/// `actions` sono quelle che cambiano commit e riscrivono file.
async fn replace_with_before(
    turn: &ChangeTurn,
    actions: &[&Inverse],
    status: WorkTreeStatus,
    leaving: Leaving,
) -> Result<(), OperationError> {
    let Leaving {
        files: derived,
        seen,
        holds_choices,
    } = leaving;
    let arrivals: Vec<_> = actions.iter().filter_map(|it| it.arrival()).collect();
    refuse_overwriting(turn, &arrivals, derived.as_ref()).await?;
    let reason = Some(Reason::undoing(holds_choices));
    let aside = Parked::put_aside(turn, &status, derived.clone(), reason, Fate::Leaving).await?;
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
    let rewritten = actions.iter().filter_map(|it| it.work());
    let rewritten = choose(rewritten.flat_map(WorkReturn::files))?;
    let plan = Plan {
        arrivals: &arrivals,
        rewritten: rewritten.as_ref(),
        mover: if actions.iter().any(|it| it.moves_branch()) {
            &HeadMover::Reset
        } else {
            &HeadMover::Switch
        },
    };
    let done = attempt(turn, &status, plan, work).await;
    if done.is_err()
        && let Some(work) = actions.iter().find_map(|it| it.work())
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
