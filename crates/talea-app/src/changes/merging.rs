//! Unione di un altro branch in quello corrente.

use std::future::ready;

use talea_core::{AnyBranch, CommitId, ErrorCode, OperationError};
use talea_git::{
    Arrival, GitError, NamedReference, fast_forward, merge, propose_merge_message, read_merge_base,
};

use super::ChangeTurn;
use super::moving::{ChangeOutcome, Relocation, relocate};
use super::parking::{LocalChanges, Reason};
use crate::undo::{Inverse, UndoLabel};

/// Unisce un branch con un commit di unione.
pub async fn merge_branch(
    turn: &ChangeTurn,
    branch: &AnyBranch,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let commit = find(turn, branch).await?;
    let relocation = Relocation {
        label: UndoLabel::Merged {
            from: branch.to_string(),
        },
        arrivals: vec![Arrival::Merge { commit }],
        local_changes,
        reason: Reason::merging(commit),
    };
    let message = propose_merge_message(git.reader(), layout, branch, commit);
    let work = async |message: String| merge(git, layout, branch, commit, &message).await;
    relocate(turn, relocation, message, work, async |from, to| {
        Ok(vec![Inverse::GoBack { from, to }])
    })
    .await
}

/// Porta il branch corrente dove si trova un altro, se ne è la continuazione.
pub async fn fast_forward_to(
    turn: &ChangeTurn,
    branch: &AnyBranch,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let commit = find(turn, branch).await?;
    let base = read_merge_base(git.reader(), layout, commit).await?;
    if base == Some(commit) {
        return Ok(ChangeOutcome::Unchanged);
    }
    let head = NamedReference::read(git.reader(), layout, "HEAD".to_owned()).await?;
    if base != head.commit() {
        return Err(OperationError::new(
            ErrorCode::CannotFastForward,
            format!("the current branch contains commits that {branch} does not"),
        ));
    }
    let relocation = Relocation {
        label: UndoLabel::FastForwarded {
            to: branch.to_string(),
        },
        arrivals: vec![Arrival::Whole {
            commit: commit.to_string(),
        }],
        local_changes,
        reason: Reason::moving(),
    };
    let work = async |()| fast_forward(git, layout, branch, commit).await;
    relocate(turn, relocation, ready(Ok(())), work, async |from, to| {
        Ok(vec![Inverse::GoBack { from, to }])
    })
    .await
}

/// Commit su cui si trova un branch. Serve un commit anche nel branch corrente.
pub async fn find(turn: &ChangeTurn, branch: &AnyBranch) -> Result<CommitId, OperationError> {
    let read = async |name| {
        let found = NamedReference::read(turn.git().reader(), turn.layout(), name).await?;
        Ok::<_, GitError>(found.commit())
    };
    let (head, found) = tokio::try_join!(read("HEAD".to_owned()), read(branch.full_name()))?;
    if head.is_none() {
        let detail = "the current branch has no commits yet";
        return Err(OperationError::new(ErrorCode::NoCommits, detail));
    }
    found.ok_or_else(|| {
        let detail = format!("the branch {branch} does not exist any more");
        OperationError::new(ErrorCode::FilesChanged, detail)
    })
}
