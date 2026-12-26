//! Scelte sui file in conflitto. Ognuna si può annullare, anche mentre l'operazione è in pausa.

use talea_core::{ChosenFiles, ConflictSide, ErrorCode, OperationError, RepositoryPath};
use talea_git::{
    GitError, StagedFile, choose_side, has_conflict_markers, mark_resolved, reopen_conflict,
};

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope};
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Tiene la versione di una delle due parti, per intero.
pub async fn choose_version(
    turn: &ChangeTurn,
    path: &RepositoryPath,
    side: ConflictSide,
) -> Result<(), OperationError> {
    let work = choose_side(turn.git(), turn.layout(), path, side);
    let label = UndoLabel::ConflictResolved {
        path: path.to_string(),
    };
    change_conflict(turn, path, label, work).await
}

/// Segna come risolto un file modificato a mano, con ciò che contiene adesso.
pub async fn resolve_as_edited(
    turn: &ChangeTurn,
    path: &RepositoryPath,
) -> Result<(), OperationError> {
    if has_conflict_markers(turn.layout(), path)? {
        let detail = format!("{path} still shows both versions");
        return Err(OperationError::new(ErrorCode::ConflictMarkersLeft, detail));
    }
    let work = mark_resolved(turn.git(), turn.layout(), path);
    let label = UndoLabel::ConflictResolved {
        path: path.to_string(),
    };
    change_conflict(turn, path, label, work).await
}

/// Fa tornare in un file già risolto tutte e due le versioni, per modificarlo a mano.
pub async fn reopen_for_editing(
    turn: &ChangeTurn,
    path: &RepositoryPath,
) -> Result<(), OperationError> {
    let work = reopen_conflict(turn.git(), turn.layout(), path);
    let label = UndoLabel::ConflictReopened {
        path: path.to_string(),
    };
    change_conflict(turn, path, label, work).await
}

/// Come [`reopen_for_editing`], ma un conflitto ancora aperto resta com'è.
pub async fn reopen_if_resolved(
    turn: &ChangeTurn,
    path: &RepositoryPath,
) -> Result<(), OperationError> {
    let staged = StagedFile::read(turn.git().reader(), turn.layout(), path).await?;
    if staged.has_conflict() {
        Ok(())
    } else {
        reopen_for_editing(turn, path).await
    }
}

async fn change_conflict(
    turn: &ChangeTurn,
    path: &RepositoryPath,
    label: UndoLabel,
    work: impl Future<Output = Result<(), GitError>>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let files = ChosenFiles::from(path.clone());
    // Il file può già contenere delle correzioni fatte a mano: scegliendo una versione sparirebbero.
    let contents = LocalWork::keep(turn, files, Scope::Files).await?;
    let before = StagedFile::read(git.reader(), layout, path).await?;
    if let Err(error) = work.await {
        contents.put_back(turn).await;
        if let Err(problem) = before.restore(git, layout).await {
            tracing::error!(%problem, "the conflict could not be put back");
        }
        return Err(error.into());
    }
    let mut actions = contents.way_back(turn).await?;
    let after = StagedFile::read(git.reader(), layout, path).await?;
    actions.push(Inverse::RestoreStagedFile { before, after });
    turn.journal().record(UndoStep::new(label, actions));
    Ok(())
}
