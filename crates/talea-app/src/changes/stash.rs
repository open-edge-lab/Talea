//! Modifiche messe da parte dall'utente.

use talea_core::{ChosenFiles, CommitId, ErrorCode, OperationError, WorkTreeStatus};
use talea_git::{
    Rewrite, apply_stash, clear_files, drop_stash, read_references, read_status, stash_files,
};

use super::ChangeTurn;
use super::attempt::refuse_if_paused;
use super::local_work::{ChangedFiles, LocalWork, Scope, choose};
use super::moving::ChangeOutcome;
use super::parking::{self, forget_left_behind};
use super::work_return::{WorkReturn, changed_since};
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
    let files = choose(ChangedFiles::of(&status).all())?;
    let stashed = parking::stash_files(turn, &status, files, message).await?;
    let (files, before, stash) = stashed.ok_or_else(nothing)?;
    if let Err(error) = clear_files(git, layout, &files).await {
        before.try_to_put_back(turn).await;
        drop_stash(git, layout, stash).await?;
        return Err(error.into());
    }
    let back = WorkReturn::prepare(turn, before, None).await?;
    let actions = vec![
        Inverse::RestoreWork(Box::new(back)),
        Inverse::DropStash { stash },
    ];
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
        // Prima di tutto, tornando indietro: se qualcosa va storto le modifiche sono di nuovo lì.
        actions.insert(0, Inverse::StoreStash { stash, message });
        forget_left_behind(turn.layout(), stash);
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
    let status = read_status(turn.git().reader(), turn.layout()).await?;
    refuse_if_paused(&status)?;
    let applied = apply_on_top(turn, &status, stash).await?;
    let outcome = match &applied.outcome {
        Ok(Rewrite::Done) => ChangeOutcome::DONE,
        // Restano nella cartella, da risolvere.
        Ok(Rewrite::Conflicts) => ChangeOutcome::Conflicts,
        refusal => {
            let refusal = match refusal {
                Ok(Rewrite::Blocked { files }) => Ok(ChangeOutcome::Blocked {
                    files: files.clone(),
                }),
                Ok(_) => Ok(ChangeOutcome::Unchanged),
                Err(error) => Err(error.clone()),
            };
            applied.take_away(turn).await?;
            return refusal.map(|outcome| (outcome, Vec::new()));
        }
    };
    let actions = match applied.before {
        Some(before) => {
            let back = WorkReturn::prepare(turn, before, applied.also_changed).await?;
            vec![Inverse::RestoreWork(Box::new(back))]
        }
        None => Vec::new(),
    };
    Ok((outcome, actions))
}

/// Com'è andato il ritorno di uno stash, e com'era la cartella prima.
#[derive(Debug)]
pub struct Applied {
    pub outcome: Result<Rewrite, OperationError>,
    /// Manca se non c'era nulla da rimettere.
    pub before: Option<LocalWork>,
    /// File cambiati fuori da quelli dello stash: succede se nel frattempo hanno preso un altro nome.
    pub also_changed: Option<ChosenFiles>,
}

/// Applica uno stash alla cartella di lavoro com'è adesso, cioè come dice `status`, anche se ha altre
/// modifiche.
pub async fn apply_on_top(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
) -> Result<Applied, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let incoming = stash_files(git.reader(), layout, stash).await?;
    let mut files = ChangedFiles::of(status).all();
    files.extend(incoming.iter().map(String::as_str));
    let before = match choose(files)? {
        Some(files) => Some(LocalWork::keep(turn, files, Scope::FilesAndStage(status)).await?),
        None => None,
    };
    let mut outcome = apply_stash(git, layout, stash)
        .await
        .map_err(OperationError::from);
    // Fra le modifiche possono esserci degli hook.
    turn.is_still_trusted().await;
    if let Ok(Rewrite::Unsure { reason }) = outcome {
        outcome = Err(OperationError::new(ErrorCode::FileNotWritable, reason));
    }
    let after: WorkTreeStatus = read_status(git.reader(), layout).await?;
    let known = before.as_ref().map(LocalWork::files);
    Ok(Applied {
        outcome,
        also_changed: changed_since(&after, status, known)?,
        before,
    })
}

impl Applied {
    /// Toglie ciò che git può aver scritto prima di fermarsi: tutto torna com'era.
    pub async fn take_away(self, turn: &ChangeTurn) -> Result<(), OperationError> {
        if let Some(files) = &self.also_changed {
            clear_files(turn.git(), turn.layout(), files).await?;
        }
        match &self.before {
            Some(before) => before.put_back(turn).await,
            None => Ok(()),
        }
    }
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
