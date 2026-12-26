//! Modifiche messe da parte dall'utente.

use talea_core::{CommitId, ErrorCode, OperationError};
use talea_git::{
    Rewrite, apply_stash, drop_stash, push_stash, read_references, read_status, stash_files,
};

use super::ChangeTurn;
use super::attempt::{attempt, refuse_if_paused};
use super::local_work::{LocalWork, Scope, changed_files, choose};
use super::moving::ChangeOutcome;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Mette da parte tutte le modifiche locali, anche ai file nuovi.
pub async fn stash_everything(
    turn: &ChangeTurn,
    message: Option<&str>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let nothing = || {
        let detail = "there are no local changes to put aside";
        OperationError::new(ErrorCode::NothingToStash, detail)
    };
    let status = read_status(git.reader(), layout).await?;
    refuse_if_paused(&status)?;
    let files = choose(changed_files(&status))?.ok_or_else(nothing)?;
    let before = LocalWork::keep(turn, files, Scope::FilesAndStage).await?;
    let stash = match push_stash(git, layout, message).await {
        Ok(stash) => stash.ok_or_else(nothing)?,
        Err(error) => {
            before.put_back(turn).await;
            return Err(error.into());
        }
    };
    let mut actions = before.way_back(turn).await?;
    actions.push(Inverse::DropStash { stash });
    let step = UndoStep::new(UndoLabel::Stashed, actions);
    turn.journal().record(step);
    Ok(())
}

/// Rimette al loro posto delle modifiche, che restano anche da parte.
pub async fn apply_kept_stash(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<ChangeOutcome, OperationError> {
    let (outcome, actions) = apply(turn, stash).await?;
    record(turn, UndoLabel::StashApplied, actions);
    Ok(outcome)
}

/// Rimette al loro posto delle modifiche e le toglie dall'elenco. Se vanno in conflitto ci restano.
pub async fn pop_kept_stash(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<ChangeOutcome, OperationError> {
    let message = message_of(turn, stash).await?;
    let (outcome, mut actions) = apply(turn, stash).await?;
    if matches!(outcome, ChangeOutcome::Done { .. }) {
        drop_stash(turn.git(), turn.layout(), stash).await?;
        actions.push(Inverse::StoreStash { stash, message });
    }
    record(turn, UndoLabel::StashPopped, actions);
    Ok(outcome)
}

pub async fn drop_kept_stash(turn: &ChangeTurn, stash: CommitId) -> Result<(), OperationError> {
    let message = message_of(turn, stash).await?;
    drop_stash(turn.git(), turn.layout(), stash).await?;
    let back = Inverse::StoreStash { stash, message };
    record(turn, UndoLabel::StashDropped, vec![back]);
    Ok(())
}

/// Senza azioni non è cambiato nulla, e non c'è nulla da annullare.
fn record(turn: &ChangeTurn, label: UndoLabel, actions: Vec<Inverse>) {
    if !actions.is_empty() {
        turn.journal().record(UndoStep::new(label, actions));
    }
}

async fn apply(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<(ChangeOutcome, Vec<Inverse>), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    refuse_if_paused(&status)?;
    let incoming = stash_files(git.reader(), layout, stash).await?;
    let mut files = changed_files(&status);
    files.extend(incoming.iter().map(String::as_str));
    let before = match choose(files)? {
        Some(files) => Some(LocalWork::keep(turn, files, Scope::FilesAndStage).await?),
        None => None,
    };
    let work = apply_stash(git, layout, stash);
    let applied = match attempt(turn, &status, &[], work).await {
        Ok(Rewrite::Done) => Ok(ChangeOutcome::DONE),
        Ok(Rewrite::Conflicts) => Ok(ChangeOutcome::Conflicts),
        Ok(Rewrite::Blocked { files }) => Err(Ok(ChangeOutcome::Blocked { files })),
        Ok(_) => Err(Ok(ChangeOutcome::Unchanged)),
        Err(error) => Err(Err(error)),
    };
    let outcome = match applied {
        Ok(outcome) => outcome,
        Err(refusal) => {
            // Git può aver già rimesso una parte dei file.
            if let Some(before) = before {
                before.put_back(turn).await;
            }
            return refusal.map(|outcome| (outcome, Vec::new()));
        }
    };
    let actions = match before {
        Some(before) => before.way_back(turn).await?,
        None => Vec::new(),
    };
    Ok((outcome, actions))
}

/// Descrizione con cui lo stash compare nell'elenco: serve per rimettercelo.
async fn message_of(turn: &ChangeTurn, stash: CommitId) -> Result<String, OperationError> {
    let references = read_references(turn.git().reader(), turn.layout()).await?;
    let mut stashes = references.stashes.into_iter();
    let known = stashes.find(|known| known.commit == stash);
    known.map(|known| known.message).ok_or_else(|| {
        let detail = format!("{stash} is no longer among the stashes");
        OperationError::new(ErrorCode::FilesChanged, detail)
    })
}
