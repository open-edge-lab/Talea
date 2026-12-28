//! Unione di un altro branch in quello corrente.

use std::future::ready;

use talea_core::{AnyBranch, CommitId, ErrorCode, OperationError};
use talea_git::{
    Arrival, ForeseenMerge, GitError, HeadMover, NamedReference, fast_forward, foresee_merge,
    merge, propose_merge_message, read_head, read_merge_bases,
};

use super::ChangeTurn;
use super::merge_obstacles::MergeReach;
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
    let (bases, head) = tokio::try_join!(
        read_merge_bases(git.reader(), layout, commit),
        read_head(git.reader(), layout),
    )?;
    if bases.contains(&commit) {
        return Ok(ChangeOutcome::Unchanged);
    }
    let foreseeing = foresee_merge(git, layout, &head, branch, commit);
    let (foresight, reach) = MergeReach::read(turn, commit, &bases, foreseeing).await?;
    let foreseen = foresight.known();
    let relocation = Relocation {
        label: UndoLabel::Merged {
            from: branch.to_string(),
        },
        arrivals: vec![foreseen.map_or(Arrival::Merge { commit }, ForeseenMerge::arrival)],
        local_changes,
        reason: Reason::merging(commit),
        merge: Some(reach),
        mover: HeadMover::Merge(branch.clone()),
    };
    let message = propose_merge_message(git.reader(), layout, branch, commit);
    let work =
        async |message: String| merge(git, layout, branch, commit, &message, &foresight).await;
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
    let bases = read_merge_bases(git.reader(), layout, commit).await?;
    if bases.contains(&commit) {
        return Ok(ChangeOutcome::Unchanged);
    }
    let head = NamedReference::read(git.reader(), layout, "HEAD".to_owned()).await?;
    if bases.first().copied() != head.commit() {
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
        merge: None,
        mover: HeadMover::Merge(branch.clone()),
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
