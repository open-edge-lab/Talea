//! Ritorno su un branch, o su un commit senza branch.

use talea_core::{ErrorCode, Head, OperationError, ReferenceName};
use talea_git::{Arrival, Destination, Rewrite, switch};

use crate::changes::ChangeTurn;

pub fn branch_of(head: &Head) -> Option<&str> {
    match head {
        Head::Branch { name, .. } | Head::Unborn { name } => Some(name),
        Head::Detached { .. } => None,
    }
}

pub async fn go_back(turn: &ChangeTurn, from: &Head, to: &Head) -> Result<Rewrite, OperationError> {
    let name = named(to)?;
    let destination = match (from, to, &name) {
        (
            Head::Branch { name: current, .. },
            Head::Branch {
                name: known,
                commit,
            },
            Some(name),
        ) if current == known => Destination::Moved {
            name,
            commit: *commit,
        },
        _ => destination(to, name.as_ref())?,
    };
    if let Some(commit) = to.commit() {
        let commit = commit.to_string();
        turn.beware_of(&[Arrival::Whole { commit }]).await?;
    }
    let is_blocked = |detail: &str| OperationError::new(ErrorCode::UndoBlocked, detail);
    match switch(turn.git(), turn.layout(), destination).await? {
        done @ (Rewrite::Done | Rewrite::Unsure { .. }) => Ok(done),
        Rewrite::Blocked { files } => Err(is_blocked(&format!(
            "local changes are in the way: {}",
            files.join(", ")
        ))),
        _ => Err(is_blocked("git did not go back")),
    }
}

pub fn named(head: &Head) -> Result<Option<ReferenceName>, OperationError> {
    match head {
        Head::Branch { name, .. } => ReferenceName::parse(name.as_str())
            .map(Some)
            .ok_or_else(|| not_possible("the branch has a name that git would not accept")),
        Head::Detached { .. } => Ok(None),
        Head::Unborn { .. } => Err(not_possible("there was no commit to go back to")),
    }
}

pub fn destination<'a>(
    head: &Head,
    name: Option<&'a ReferenceName>,
) -> Result<Destination<'a>, OperationError> {
    let commit = head.commit().map(Destination::Commit);
    name.map(Destination::Branch)
        .or(commit)
        .ok_or_else(|| not_possible("there was no commit to go back to"))
}

fn not_possible(detail: &str) -> OperationError {
    OperationError::new(ErrorCode::UndoNotPossible, detail)
}
