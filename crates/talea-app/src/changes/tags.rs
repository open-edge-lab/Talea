//! Tag: creazione ed eliminazione.

use talea_core::{CommitId, CommitMessage, OperationError, ReferenceName};
use talea_git::{NamedReference, create_tag, delete_tag};

use super::ChangeTurn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

pub async fn create_new_tag(
    turn: &ChangeTurn,
    name: &ReferenceName,
    commit: CommitId,
    message: Option<&CommitMessage>,
) -> Result<(), OperationError> {
    let label = UndoLabel::TagCreated {
        name: name.to_string(),
    };
    let work = create_tag(turn.git(), turn.layout(), name, commit, message);
    change_tag(turn, name, label, work).await
}

pub async fn delete_known_tag(
    turn: &ChangeTurn,
    name: &ReferenceName,
) -> Result<(), OperationError> {
    let label = UndoLabel::TagDeleted {
        name: name.to_string(),
    };
    let work = delete_tag(turn.git(), turn.layout(), name);
    change_tag(turn, name, label, work).await
}

async fn change_tag(
    turn: &ChangeTurn,
    name: &ReferenceName,
    label: UndoLabel,
    work: impl Future<Output = Result<(), talea_git::GitError>>,
) -> Result<(), OperationError> {
    let read = async || {
        let tag = NamedReference::tag(name);
        NamedReference::read(turn.git().reader(), turn.layout(), tag).await
    };
    let before = read().await?;
    work.await?;
    let after = read().await?;
    let back = Inverse::SetReference { before, after };
    turn.journal().record(UndoStep::new(label, vec![back]));
    Ok(())
}
