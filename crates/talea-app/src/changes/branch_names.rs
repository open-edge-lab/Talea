//! Dare un altro nome a un branch locale, o eliminarlo.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{ErrorCode, OperationError, ReferenceName};
use talea_git::{NamedReference, count_only_in_branch, read_branch_settings};

use super::ChangeTurn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

pub async fn rename_branch(
    turn: &ChangeTurn,
    name: &ReferenceName,
    new_name: &ReferenceName,
) -> Result<(), OperationError> {
    talea_git::rename_branch(turn.git(), turn.layout(), name, new_name).await?;
    let label = UndoLabel::BranchRenamed {
        from: name.to_string(),
        to: new_name.to_string(),
    };
    let back = Inverse::RenameBranch {
        from: new_name.clone(),
        to: name.clone(),
    };
    turn.journal().record(UndoStep::new(label, vec![back]));
    Ok(())
}

/// Com'è andata l'eliminazione di un branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BranchDeletion {
    Deleted,
    /// Non è stato eliminato, perché dei commit si trovano soltanto lì.
    Unmerged {
        commits: u64,
    },
}

/// Elimina un branch, se nessun commit si trova soltanto lì.
pub async fn delete_merged_branch(
    turn: &ChangeTurn,
    name: &ReferenceName,
) -> Result<BranchDeletion, OperationError> {
    let commits = count_only_in_branch(turn.git().reader(), turn.layout(), name).await?;
    if commits > 0 {
        return Ok(BranchDeletion::Unmerged { commits });
    }
    delete_branch(turn, name).await?;
    Ok(BranchDeletion::Deleted)
}

/// Elimina un branch, con i commit che si trovano soltanto lì.
pub async fn delete_branch(turn: &ChangeTurn, name: &ReferenceName) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let branch = NamedReference::branch(name);
    let known = NamedReference::read(git.reader(), layout, branch).await?;
    let commit = known.commit().ok_or_else(|| {
        let detail = format!("the branch {name} does not exist any more");
        OperationError::new(ErrorCode::FilesChanged, detail)
    })?;
    let settings = read_branch_settings(git.reader(), layout, name).await?;
    talea_git::delete_branch(git, layout, name).await?;
    let label = UndoLabel::BranchDeleted {
        name: name.to_string(),
    };
    let back = Inverse::RestoreBranch {
        name: name.clone(),
        commit,
        settings,
    };
    turn.journal().record(UndoStep::new(label, vec![back]));
    Ok(())
}
