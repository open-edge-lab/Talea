//! Annulla: come tornare a prima delle ultime modifiche.
//!
//! Vale per quelle fatte da questo processo, finché resta acceso. Ogni passo ricorda com'era il
//! repository prima e dopo: se nel frattempo è cambiato qualcosa proprio lì, non si torna indietro.

mod going_back;
mod heads;
mod inverse;
mod journal;
mod label;
mod remotes;

use talea_core::{ErrorCode, OperationError, WorkTreeStatus};
use talea_git::{Stamps, read_status, restore_stage, save_stage};

pub use self::going_back::{Leaving, go_back_through};
pub use self::inverse::Inverse;
pub use self::journal::{Moment, UndoJournal, UndoStep};
pub use self::label::{UndoLabel, short};
pub use self::remotes::RemoteInverse;
use crate::changes::{ChangeTurn, LocalWork, Scope, WorkReturn, choose, forget_choice, parse_all};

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
    let changes_commit = step.actions.iter().any(|it| it.arrival().is_some());
    for action in &step.actions {
        // Non deve impedire di annullare il resto.
        if changes_commit && action.is_overtaken(turn).await? {
            continue;
        }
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
    let went = go_back_through(turn, actions, status, leaving).await?;
    went.left_name.map_or(Ok(()), Err)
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
