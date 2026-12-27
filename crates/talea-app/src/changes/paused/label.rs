//! Come chiamare un'operazione in pausa che si è appena conclusa.

use talea_core::{CommitId, Head, OperationError, PausedOperation, References};
use talea_git::read_commit;

use crate::changes::ChangeTurn;
use crate::undo::UndoLabel;

pub async fn label_of(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    after: &Head,
    known: &References,
) -> Result<UndoLabel, OperationError> {
    let subject = async |commit: Option<CommitId>| {
        // Di una serie di commit si ricorda l'ultimo creato.
        let Some(commit) = commit.or(after.commit()) else {
            return Ok(String::new());
        };
        let details = read_commit(turn.git().reader(), turn.layout(), commit).await;
        details.map(|details| details.subject)
    };
    Ok(match paused {
        PausedOperation::Merge { from, commit } => UndoLabel::Merged {
            from: from.clone().unwrap_or_else(|| name_of(*commit, known)),
        },
        PausedOperation::Rebase { onto, .. } => UndoLabel::Rebased {
            onto: name_of(*onto, known),
        },
        PausedOperation::CherryPick { commit, .. } => UndoLabel::CherryPicked {
            subject: subject(*commit).await?,
        },
        PausedOperation::Revert { commit, .. } => UndoLabel::Reverted {
            subject: subject(*commit).await?,
        },
        PausedOperation::ApplyPatches { .. } => UndoLabel::CherryPicked {
            subject: subject(None).await?,
        },
        PausedOperation::WorkReturn { .. } => UndoLabel::StashPopped,
    })
}

/// Nome di un branch che si trova su quel commit, o l'inizio del suo SHA.
fn name_of(commit: CommitId, known: &References) -> String {
    let local = known.branches.iter().find(|it| it.commit == commit);
    let local = local.map(|branch| branch.name.clone());
    let remote = || {
        let mut branches = known.remote_branches.iter();
        let found = branches.find(|it| it.commit == commit)?;
        Some(format!("{}/{}", found.remote, found.name))
    };
    local.or_else(remote).unwrap_or_else(|| {
        let mut name = commit.to_string();
        name.truncate(7);
        name
    })
}
