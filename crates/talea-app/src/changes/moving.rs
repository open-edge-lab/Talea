//! Operazioni che portano la cartella di lavoro su un altro commit.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{Head, OperationError};
use talea_git::{GitError, Rewrite, read_head, read_status};

use super::ChangeTurn;
use super::attempt::{attempt, refuse_if_paused};
use super::parking::{LocalChanges, Parked, still_in_the_way};
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Com'è andata un'operazione che riscrive dei file di lavoro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ChangeOutcome {
    Done {
        /// Vero se le modifiche locali, messe da parte, sono rimaste in uno stash perché vanno in
        /// conflitto.
        is_work_stashed: bool,
    },
    /// Non è cambiato nulla: queste modifiche locali andrebbero perse.
    Blocked { files: Vec<String> },
    /// Alcuni file hanno due versioni fra cui scegliere.
    Conflicts,
}

impl ChangeOutcome {
    pub const DONE: Self = Self::Done {
        is_work_stashed: false,
    };
}

/// Spostamento da eseguire.
#[derive(Debug, Clone)]
pub struct Relocation<'a> {
    pub label: UndoLabel,
    /// Commit da cui arrivano i file, o un riferimento che ci porta.
    pub target: &'a str,
    pub local_changes: LocalChanges,
}

/// Esegue `work` e prepara il ritorno, che `back` ricava da dove si è arrivati e da dove si era.
///
/// Riesce, non cambia nulla, oppure si ferma sui conflitti.
pub async fn relocate(
    turn: &ChangeTurn,
    relocation: Relocation<'_>,
    work: impl Future<Output = Result<Rewrite, GitError>>,
    back: impl FnOnce(Head, Head) -> Vec<Inverse>,
) -> Result<ChangeOutcome, OperationError> {
    let Relocation {
        label,
        target,
        local_changes,
    } = relocation;
    let (git, layout) = (turn.git(), turn.layout());
    let mut before = read_status(git.reader(), layout).await?;
    refuse_if_paused(&before)?;
    let parked = match local_changes {
        LocalChanges::Keep => None,
        LocalChanges::PutAside => Parked::put_aside(turn, &before).await?,
    };
    if parked.is_some() {
        before = read_status(git.reader(), layout).await?;
    }
    let refusal = match attempt(turn, &before, target, work).await {
        Ok(Rewrite::Done) => None,
        Ok(Rewrite::Conflicts) => return Ok(ChangeOutcome::Conflicts),
        Ok(Rewrite::Blocked { files }) => Some(Ok(files)),
        Err(error) => Some(Err(error)),
    };
    if let Some(refusal) = refusal {
        let is_put_aside = parked.is_some();
        if let Some(parked) = parked {
            parked.give_back(turn).await;
        }
        let files = refusal?;
        return if is_put_aside {
            Err(still_in_the_way(&files))
        } else {
            Ok(ChangeOutcome::Blocked { files })
        };
    }
    let after = read_head(git.reader(), layout).await?;
    let is_reversible = before.head.commit().is_some();
    let mut actions = back(after, before.head);
    let mut is_work_stashed = false;
    if let Some(parked) = parked {
        let restored = parked.restore(turn, actions).await?;
        actions = restored.actions;
        is_work_stashed = restored.is_work_stashed;
    }
    if is_reversible {
        turn.journal().record(UndoStep::new(label, actions));
    }
    Ok(ChangeOutcome::Done { is_work_stashed })
}
