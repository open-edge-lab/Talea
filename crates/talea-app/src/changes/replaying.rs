//! Commit che si riapplicano altrove: rebase, copia di un commit e commit contrario.

use std::future::ready;

use talea_core::{AnyBranch, CommitId, Head, OperationError, References};
use talea_git::{
    Arrival, HeadMover, NamedReference, Pick, Replaying, pick, read_commit, read_head,
    read_movements_of, read_references, rebase,
};

use super::ChangeTurn;
use super::merging::{Incoming, find};
use super::moving::{ChangeOutcome, Relocation, relocate};
use super::parking::{LocalChanges, Reason};
use crate::undo::{Inverse, UndoLabel};

/// Fa partire il branch corrente da un altro, riapplicandovi sopra i propri commit.
pub async fn rebase_onto(
    turn: &ChangeTurn,
    branch: &AnyBranch,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let incoming = Incoming {
        commit: find(turn, branch).await?,
        branch: branch.clone(),
        label: UndoLabel::Rebased {
            onto: branch.to_string(),
        },
        aside: local_changes.into(),
        lets_choose: false,
        into: None,
    };
    replay_onto(turn, incoming, Replaying::default()).await
}

/// Come [`rebase_onto`], su un commit che si conosce già.
pub async fn replay_onto(
    turn: &ChangeTurn,
    incoming: Incoming,
    replaying: Replaying,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let onto = incoming.commit;
    let known = read_references(git.reader(), layout).await?;
    let relocation = Relocation {
        reason: incoming.reason(Reason::rebasing(onto)),
        label: incoming.label,
        arrivals: vec![
            Arrival::Whole {
                commit: onto.to_string(),
            },
            Arrival::Replay {
                onto: onto.to_string(),
            },
        ],
        aside: incoming.aside,
        into: incoming.into,
        merge: None,
        mover: HeadMover::Rebase,
    };
    let work = async |()| rebase(git, layout, onto, replaying).await;
    let outcome = relocate(turn, relocation, ready(Ok(())), work, async |from, to| {
        let moved = other_branches_moved(turn, &known, &from).await?;
        let back = Inverse::GoBack { from, to };
        Ok([back].into_iter().chain(moved).collect())
    })
    .await;
    if outcome.is_err() {
        // Se il branch corrente non è tornato dov'era il rebase è riuscito, e gli altri lo hanno seguito: si è fermato
        // qualcosa che veniva dopo.
        let current = read_head(git.reader(), layout).await?;
        if current == known.head {
            for action in other_branches_moved(turn, &known, &current).await? {
                action.apply(turn).await?;
            }
        }
    }
    outcome
}

/// Come riportare indietro gli altri branch spostati da un rebase: succede se l'utente ha chiesto a git
/// di aggiornarli insieme a quello corrente (`rebase.updateRefs`). Quelli mossi intanto da qualcun altro, per esempio
/// lavorando in una cartella collegata, restano dove sono.
pub async fn other_branches_moved(
    turn: &ChangeTurn,
    before: &References,
    current: &Head,
) -> Result<Vec<Inverse>, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let after = read_references(git, layout).await?;
    let is_current =
        |name: &str| matches!(current, Head::Branch { name: known, .. } if known == name);
    let mut moved = Vec::new();
    for known in before.branches.iter().filter(|it| !is_current(&it.name)) {
        let mut now = after.branches.iter().filter(|now| now.name == known.name);
        let Some(now) = now.next().filter(|now| now.commit != known.commit) else {
            continue;
        };
        let name = format!("refs/heads/{}", known.name);
        let movements = read_movements_of(git, layout, &name, known.commit).await?;
        if matches!(movements.as_deref(), Some([only]) if only.is_along_with_a_rebase()) {
            moved.push(Inverse::SetReference {
                before: NamedReference::at(name.clone(), known.commit),
                after: NamedReference::at(name, now.commit),
            });
        }
    }
    Ok(moved)
}

/// Applica al branch corrente le modifiche di un commit, o quelle contrarie.
pub async fn pick_commit(
    turn: &ChangeTurn,
    commit: CommitId,
    kind: Pick,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let details = read_commit(git.reader(), layout, commit).await?;
    let parent = details.parents.first().map(ToString::to_string);
    let commit_name = commit.to_string();
    let arrivals = match (kind, parent) {
        (Pick::Copy, Some(from)) => vec![Arrival::Change {
            from,
            to: commit_name,
        }],
        (Pick::Copy, None) => vec![Arrival::Whole {
            commit: commit_name,
        }],
        (Pick::Opposite, Some(to)) => vec![Arrival::Change {
            from: commit_name,
            to,
        }],
        // Il contrario del primo commit toglie dei file e basta.
        (Pick::Opposite, None) => Vec::new(),
    };
    let subject = details.subject;
    let relocation = Relocation {
        label: match kind {
            Pick::Copy => UndoLabel::CherryPicked { subject },
            Pick::Opposite => UndoLabel::Reverted { subject },
        },
        arrivals,
        aside: local_changes.into(),
        into: None,
        reason: match kind {
            Pick::Copy => Reason::copying(commit),
            Pick::Opposite => Reason::reverting(commit),
        },
        merge: None,
        mover: match kind {
            Pick::Copy => HeadMover::CherryPick,
            Pick::Opposite => HeadMover::Revert,
        },
    };
    let is_merge = details.parents.len() > 1;
    let work = async |()| pick(git, layout, commit, is_merge, kind).await;
    relocate(turn, relocation, ready(Ok(())), work, async |from, to| {
        Ok(vec![Inverse::GoBack { from, to }])
    })
    .await
}
