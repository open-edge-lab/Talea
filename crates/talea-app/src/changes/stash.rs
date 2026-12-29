//! Modifiche messe da parte dall'utente.

mod applying;
mod completing;
mod in_the_folder;
mod making_way;

use talea_core::{CommitId, ErrorCode, OperationError};
use talea_git::{
    Clearing, GitError, Rewrite, clear_files, drop_stash, read_references, read_status,
};

pub use self::applying::{Applied, KnownStash, apply_on_top};
pub use self::in_the_folder::{is_in_the_folder, replace_taken_away};
use super::ChangeTurn;
use super::attempt::refuse_if_paused;
use super::local_work::{ChangedFiles, choose};
use super::moving::ChangeOutcome;
use super::parking::{self, forget_left_behind, is_left_behind};
use super::unregistered::{Fate, keep_what_a_stash_loses, telling_of_copies};
use super::work_return::WorkReturn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Mette da parte tutte le modifiche locali, anche ai file nuovi. Restituisce i file di cui una copia è nel cestino,
/// perché lo stash non li può contenere interi.
pub async fn stash_everything(
    turn: &ChangeTurn,
    message: Option<&str>,
) -> Result<Vec<String>, OperationError> {
    telling_of_copies(turn, put_everything_aside(turn, message)).await?;
    Ok(turn.kept_in_trash().take().await)
}

async fn put_everything_aside(
    turn: &ChangeTurn,
    message: Option<&str>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    refuse_if_paused(&status)?;
    let files = choose(ChangedFiles::of(&status).all())?;
    let stashed = parking::stash_files(turn, &status, files, message).await?;
    let (files, before, stash) = stashed.ok_or_else(|| {
        let detail = "there are no local changes to put aside";
        OperationError::new(ErrorCode::NothingToStash, detail)
    })?;
    if let Err(error) = keep_what_a_stash_loses(turn, &before, Fate::Leaving).await {
        // La cartella è ancora com'era.
        drop_stash(git, layout, stash).await?;
        return Err(error);
    }
    let clearing = Clearing::AllOrNone;
    if let Err(error) = clear_files(git, layout, &files, before.stamps(), clearing).await {
        // Se la copia era vecchia i file sono rimasti dov'erano.
        let is_touched = !matches!(error, GitError::Outdated { .. });
        if !before.undo_clearing(turn, |_| is_touched).await? {
            return Err(parking::stashed(&error.to_string()));
        }
        drop_stash(git, layout, stash).await?;
        return Err(error.into());
    }
    let back = WorkReturn::after_git(turn, before, None).await?;
    let back = Inverse::RestoreWork(Box::new(back));
    let actions = vec![back, Inverse::DropStash { stash }];
    record(turn, UndoLabel::Stashed, actions);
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

/// Rimette al loro posto delle modifiche e le toglie dall'elenco. Ci restano se vanno in conflitto, o se non
/// si può rimettere in stage ciò che lo era.
pub async fn pop_kept_stash(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<ChangeOutcome, OperationError> {
    let message = message_of(turn, stash).await?;
    if is_left_behind(turn.layout(), stash) {
        replace_taken_away(turn, stash).await?;
    }
    let (outcome, mut actions) = apply(turn, stash).await?;
    let is_whole = matches!(
        outcome,
        ChangeOutcome::Done {
            is_work_stashed: false,
            ..
        }
    );
    if is_whole {
        drop_stash(turn.git(), turn.layout(), stash).await?;
        // Prima di tutto, tornando indietro: se qualcosa va storto le modifiche sono di nuovo lì.
        actions.insert(0, Inverse::StoreStash { stash, message });
    }
    if !actions.is_empty() {
        // L'utente le ha riprese, anche se restano dei conflitti da risolvere.
        forget_left_behind(turn.layout(), stash);
    }
    record(turn, UndoLabel::StashPopped, actions);
    Ok(outcome)
}

/// Smette di proporre delle modifiche rimaste indietro. Restano nel loro stash.
pub async fn stop_offering(turn: &ChangeTurn, stash: CommitId) -> Result<(), OperationError> {
    if is_left_behind(turn.layout(), stash) {
        replace_taken_away(turn, stash).await?;
        forget_left_behind(turn.layout(), stash);
    }
    Ok(())
}

pub async fn drop_kept_stash(turn: &ChangeTurn, stash: CommitId) -> Result<(), OperationError> {
    let message = message_of(turn, stash).await?;
    drop_stash(turn.git(), turn.layout(), stash).await?;
    // Se aspettava la fine di un'operazione non aspetta più: a differenza che dal terminale, l'utente ha visto quale
    // era.
    forget_left_behind(turn.layout(), stash);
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
    let (status, stash) = tokio::try_join!(
        read_status(turn.git().reader(), turn.layout()),
        KnownStash::read(turn, stash),
    )?;
    refuse_if_paused(&status)?;
    let applied = apply_on_top(turn, &status, &stash).await?;
    let outcome = match &applied.outcome {
        Ok(Rewrite::Done) => ChangeOutcome::done(turn, !applied.is_whole).await,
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
            let back = WorkReturn::after_git(turn, before, applied.also_changed).await?;
            vec![Inverse::RestoreWork(Box::new(back))]
        }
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
