//! Operazioni in pausa: si continuano, si salta un commit o si abbandonano.
//!
//! Che cosa è in pausa si legge sempre dal repository: può averla cominciata il terminale, o un Talea
//! chiuso nel frattempo.

use std::collections::BTreeSet;

use talea_core::{
    CommitId, ErrorCode, Head, OperationError, PausedOperation, References, WorkTreeStatus,
};
use talea_git::{
    Rewrite, Step, read_commit, read_references, read_start, read_status, restore_from_stage,
    resume,
};
use tokio_util::sync::CancellationToken;

use super::ChangeTurn;
use super::local_work::choose;
use super::moving::{ChangeOutcome, complete};
use super::parking::Parked;
use super::replaying::other_branches_moved;
use crate::undo::{Inverse, UndoLabel};

/// Operazione in pausa, e da dove era partita.
struct Suspended {
    paused: PausedOperation,
    /// Manca se git non lo ricorda.
    start: Option<Head>,
    status: WorkTreeStatus,
}

impl Suspended {
    async fn read(turn: &ChangeTurn) -> Result<Self, OperationError> {
        let status = read_status(turn.git().reader(), turn.layout()).await?;
        let paused = status.paused.clone().ok_or_else(|| {
            let detail = "there is no paused operation";
            OperationError::new(ErrorCode::NothingPaused, detail)
        })?;
        let start = read_start(turn.layout(), &paused, &status.head).await;
        Ok(Self {
            paused,
            start,
            status,
        })
    }

    /// Modifiche locali che aspettano la fine dell'operazione.
    async fn waiting(&self, turn: &ChangeTurn) -> Result<Option<Parked>, OperationError> {
        match &self.start {
            Some(start) => Parked::take_waiting(turn, start).await,
            None => Ok(None),
        }
    }
}

/// Registra ciò che è stato risolto e va avanti. Un rebase può fermarsi di nuovo al commit successivo.
pub async fn continue_paused(turn: &ChangeTurn) -> Result<ChangeOutcome, OperationError> {
    let suspended = Suspended::read(turn).await?;
    if !suspended.status.conflicted.is_empty() {
        let detail = "some files are still in conflict";
        return Err(OperationError::new(ErrorCode::ConflictsLeft, detail));
    }
    advance(turn, suspended, Step::Continue).await
}

/// Lascia perdere il commit su cui l'operazione si è fermata e passa al successivo.
pub async fn skip_paused(turn: &ChangeTurn) -> Result<ChangeOutcome, OperationError> {
    let suspended = Suspended::read(turn).await?;
    if matches!(suspended.paused, PausedOperation::Merge { .. }) {
        let detail = "a merge has no commits to skip";
        return Err(OperationError::new(ErrorCode::NothingPaused, detail));
    }
    advance(turn, suspended, Step::Skip).await
}

async fn advance(
    turn: &ChangeTurn,
    suspended: Suspended,
    step: Step,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let known = read_references(git.reader(), layout).await?;
    let mut rewrite = {
        let interruption = turn.repository().interruptible();
        resume(git, layout, &suspended.paused, step, &interruption.token).await
    };
    if matches!(rewrite, Ok(Rewrite::Nothing)) {
        // Risolto tenendo tutto com'era: il commit sarebbe vuoto, e git aspetta che lo si salti.
        let never = CancellationToken::new();
        rewrite = resume(git, layout, &suspended.paused, Step::Skip, &never).await;
    }
    let after = read_status(git.reader(), layout).await?;
    if after.paused.is_some() {
        return Ok(match rewrite? {
            Rewrite::Refused { output } => ChangeOutcome::Refused { output },
            Rewrite::Blocked { files } => ChangeOutcome::Blocked { files },
            _ if after.conflicted.is_empty() => ChangeOutcome::Paused,
            _ => ChangeOutcome::Conflicts,
        });
    }
    // È finita, anche se qualcosa è andato storto: conta dove si trova il branch, perché
    // un'interruzione può arrivare a commit già creato, mentre lavora un hook.
    if let Err(error) = rewrite {
        if after.head == suspended.status.head {
            return Err(error.into());
        }
        replace_stale_files(turn, &suspended.status, &after).await?;
    }
    finish(turn, suspended, &after.head, &known).await
}

/// Su Windows git prosegue anche se non riesce a sostituire un file tenuto aperto da un altro programma,
/// che resta con il vecchio contenuto e sembra una modifica locale.
async fn replace_stale_files(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    after: &WorkTreeStatus,
) -> Result<(), OperationError> {
    let known: BTreeSet<_> = before.unstaged.iter().map(|file| &file.path).collect();
    let stale = after.unstaged.iter().map(|file| &file.path);
    let stale = stale.filter(|path| !known.contains(path));
    if let Some(stale) = choose(stale.map(String::as_str))? {
        restore_from_stage(turn.git(), turn.layout(), &stale).await?;
    }
    Ok(())
}

async fn finish(
    turn: &ChangeTurn,
    suspended: Suspended,
    after: &Head,
    known: &References,
) -> Result<ChangeOutcome, OperationError> {
    turn.journal().forget_conflicts();
    let parked = suspended.waiting(turn).await?;
    let Suspended { paused, start, .. } = suspended;
    let Some(start) = start else {
        return Ok(ChangeOutcome::DONE);
    };
    if *after == start {
        if let Some(parked) = parked {
            parked.give_back(turn).await;
        }
        return Ok(ChangeOutcome::Unchanged);
    }
    let label = label_of(turn, &paused, after, known).await?;
    let mut actions = vec![Inverse::GoBack {
        from: after.clone(),
        to: start,
    }];
    if matches!(paused, PausedOperation::Rebase { .. }) {
        actions.extend(other_branches_moved(turn, known, after).await?);
    }
    complete(turn, label, actions, parked).await
}

/// Come chiamare ciò che si è appena concluso.
async fn label_of(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    after: &Head,
    known: &References,
) -> Result<UndoLabel, OperationError> {
    let subject = async |commit: Option<CommitId>| {
        // Di una serie di commit si ricorda l'ultimo creato.
        let Some(commit) = commit.or(after.commit()) else {
            return Ok(String::new());
        };
        let details = read_commit(turn.git().reader(), turn.layout(), commit).await;
        details.map(|details| details.subject)
    };
    Ok(match paused {
        PausedOperation::Merge { from, commit } => UndoLabel::Merged {
            from: from.clone().unwrap_or_else(|| name_of(*commit, known)),
        },
        PausedOperation::Rebase { onto, .. } => UndoLabel::Rebased {
            onto: name_of(*onto, known),
        },
        PausedOperation::CherryPick { commit } => UndoLabel::CherryPicked {
            subject: subject(*commit).await?,
        },
        PausedOperation::Revert { commit } => UndoLabel::Reverted {
            subject: subject(*commit).await?,
        },
        PausedOperation::ApplyPatches => UndoLabel::CherryPicked {
            subject: subject(None).await?,
        },
    })
}

/// Nome di un branch che si trova su quel commit, o l'inizio del suo SHA.
fn name_of(commit: CommitId, known: &References) -> String {
    let local = known.branches.iter().find(|it| it.commit == commit);
    let local = local.map(|branch| branch.name.clone());
    let remote = || {
        let mut branches = known.remote_branches.iter();
        let found = branches.find(|it| it.commit == commit)?;
        Some(format!("{}/{}", found.remote, found.name))
    };
    local.or_else(remote).unwrap_or_else(|| {
        let mut name = commit.to_string();
        name.truncate(7);
        name
    })
}

/// Rimette tutto com'era prima dell'operazione. Le scelte fatte sui conflitti vanno perse.
pub async fn abandon_paused(turn: &ChangeTurn) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let suspended = Suspended::read(turn).await?;
    let abort = async || {
        let never = CancellationToken::new();
        resume(git, layout, &suspended.paused, Step::Abort, &never).await
    };
    if abort().await.is_err() {
        // Git non torna indietro se un file già unito è stato modificato ancora: anche quelle modifiche
        // fanno parte di ciò a cui si rinuncia.
        let status = read_status(git.reader(), layout).await?;
        let staged: BTreeSet<_> = status.staged.iter().map(|file| &file.path).collect();
        let edited = status.unstaged.iter().map(|file| &file.path);
        let edited = edited.filter(|path| staged.contains(path));
        if let Some(edited) = choose(edited.map(String::as_str))? {
            restore_from_stage(git, layout, &edited).await?;
        }
        abort().await?;
    }
    turn.journal().forget_conflicts();
    if let Some(parked) = suspended.waiting(turn).await? {
        parked.give_back(turn).await;
    }
    Ok(())
}
