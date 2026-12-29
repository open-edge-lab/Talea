//! Unione di un altro branch in quello corrente.

use std::future::ready;

use talea_core::{AnyBranch, CommitId, ErrorCode, Head, OperationError};
use talea_git::{
    Arrival, ForeseenMerge, HeadMover, MergeSource, NamedReference, fast_forward, foresee_merge,
    merge, propose_merge_message, read_head, read_merge_bases,
};

use super::ChangeTurn;
use super::in_the_way::SetAside;
use super::merge_obstacles::MergeReach;
use super::moving::{ChangeOutcome, Relocation, relocate};
use super::parking::{LocalChanges, Reason};
use crate::undo::{Inverse, UndoLabel};

/// Un commit da portare nel branch corrente.
#[derive(Debug, Clone)]
pub struct Incoming {
    pub commit: CommitId,
    /// Branch che ci porta: è il nome che l'utente conosce.
    pub branch: AnyBranch,
    pub label: UndoLabel,
    pub aside: SetAside,
    /// Vero se, dove le modifiche locali si scontrano con ciò che arriva, l'utente sceglie subito.
    pub lets_choose: bool,
    /// Nome del branch in cui portarlo, se da quando lo si è deciso l'utente può essere passato a un altro.
    pub into: Option<String>,
}

impl Incoming {
    /// Come si riconoscono le modifiche messe da parte.
    pub fn reason(&self, reason: Reason) -> Reason {
        if self.lets_choose {
            reason.letting_choose()
        } else {
            reason
        }
    }
}

/// Da dove parte un'unione.
#[derive(Debug)]
pub struct MergeStart {
    pub head: Head,
    /// Gli ultimi commit in comune con quello che arriva.
    pub bases: Vec<CommitId>,
}

impl MergeStart {
    pub async fn read(turn: &ChangeTurn, commit: CommitId) -> Result<Self, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let (bases, head) = tokio::try_join!(
            read_merge_bases(git, layout, commit),
            read_head(git, layout)
        )?;
        Ok(Self { head, bases })
    }
}

/// Unisce un branch con un commit di unione.
pub async fn merge_branch(
    turn: &ChangeTurn,
    branch: &AnyBranch,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let incoming = Incoming {
        commit: find(turn, branch).await?,
        branch: branch.clone(),
        label: UndoLabel::Merged {
            from: branch.to_string(),
        },
        aside: local_changes.into(),
        lets_choose: false,
        into: None,
    };
    let start = MergeStart::read(turn, incoming.commit).await?;
    merge_commit(turn, incoming, MergeSource::Branch(branch.clone()), &start).await
}

/// Come [`merge_branch`], per un commit che si conosce già. `source` è come lo racconta il messaggio.
pub async fn merge_commit(
    turn: &ChangeTurn,
    incoming: Incoming,
    source: MergeSource,
    start: &MergeStart,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let (commit, branch) = (incoming.commit, &incoming.branch);
    let MergeStart { head, bases } = start;
    if bases.contains(&commit) {
        return Ok(ChangeOutcome::Unchanged);
    }
    let foreseeing = foresee_merge(git, layout, head, branch, commit);
    let (foresight, reach) = MergeReach::read(turn, commit, bases, foreseeing).await?;
    let foreseen = foresight.known();
    let relocation = Relocation {
        label: incoming.label.clone(),
        arrivals: vec![foreseen.map_or(Arrival::Merge { commit }, ForeseenMerge::arrival)],
        aside: incoming.aside,
        into: incoming.into.clone(),
        reason: incoming.reason(Reason::merging(commit)),
        merge: Some(reach),
        mover: HeadMover::Merge(branch.clone()),
    };
    let message = propose_merge_message(git.reader(), layout, &source, commit);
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
    let incoming = Incoming {
        commit,
        branch: branch.clone(),
        label: UndoLabel::FastForwarded {
            to: branch.to_string(),
        },
        aside: local_changes.into(),
        lets_choose: false,
        into: None,
    };
    advance_to(turn, &incoming).await
}

/// Porta il branch corrente a un commit che ne è la continuazione. Può anche non averne ancora nessuno.
pub async fn advance_to(
    turn: &ChangeTurn,
    incoming: &Incoming,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let (commit, branch) = (incoming.commit, &incoming.branch);
    let relocation = Relocation {
        label: incoming.label.clone(),
        arrivals: vec![Arrival::Whole {
            commit: commit.to_string(),
        }],
        aside: incoming.aside,
        into: incoming.into.clone(),
        reason: incoming.reason(Reason::moving()),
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
    let (git, layout) = (turn.git().reader(), turn.layout());
    let finding = async {
        match branch {
            AnyBranch::Local { .. } => NamedReference::read(git, layout, branch.full_name()).await,
            // Quello che vede l'utente, e non un altro che per il disco ha lo stesso nome.
            AnyBranch::Remote { .. } => {
                NamedReference::read_listed(git, layout, branch.full_name()).await
            }
        }
    };
    let head = NamedReference::read(git, layout, "HEAD".to_owned());
    let (head, found) = tokio::try_join!(head, finding)?;
    if !head.exists() {
        let detail = "the current branch has no commits yet";
        return Err(OperationError::new(ErrorCode::NoCommits, detail));
    }
    found.commit().ok_or_else(|| {
        let detail = format!("the branch {branch} does not exist any more");
        OperationError::new(ErrorCode::FilesChanged, detail)
    })
}
