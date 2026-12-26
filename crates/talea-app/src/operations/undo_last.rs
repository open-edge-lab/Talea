//! `undo.last`: annulla l'ultima modifica fatta con Talea.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{CommitMessage, OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;
use crate::undo::{UndoLabel, undo_last};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoLastInput {
    pub repository: RepositoryId,
    /// Numero della modifica da annullare, come lo dà `undo.next`. Se nel frattempo ce n'è stata un'altra non
    /// si annulla nulla.
    pub step: u64,
}

/// Modifica annullata.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Undone {
    pub change: UndoLabel,
    /// Messaggio del commit annullato, per poterlo riprendere.
    pub message: Option<CommitMessage>,
}

impl Operation for UndoLastInput {
    const NAME: &'static str = "undo.last";
    const RISK: Risk = Risk::LocalWrite;

    type Output = Undone;

    async fn run(self, state: &AppState) -> Result<Undone, OperationError> {
        let turn = state.change(&self.repository).await?;
        let step = undo_last(&turn, self.step).await?;
        Ok(Undone {
            change: step.label,
            message: step.message,
        })
    }
}
