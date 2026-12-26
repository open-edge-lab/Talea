//! `undo.next`: che cosa si annullerebbe adesso.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;
use crate::undo::UndoLabel;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoNextInput {
    pub repository: RepositoryId,
}

/// Modifica che si può annullare.
#[derive(Debug, Serialize, JsonSchema)]
pub struct NextUndo {
    /// Numero da indicare a `undo.last`.
    pub step: u64,
    pub change: UndoLabel,
}

impl Operation for UndoNextInput {
    const NAME: &'static str = "undo.next";
    const RISK: Risk = Risk::Read;

    type Output = Option<NextUndo>;

    async fn run(self, state: &AppState) -> Result<Option<NextUndo>, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let next = repository
            .undo()
            .next(state.git().await?, repository.layout());
        let next = repository.queue().run(Self::RISK, next).await?;
        Ok(next.map(|step| NextUndo {
            step: step.id,
            change: step.label,
        }))
    }
}
