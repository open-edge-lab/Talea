//! `undo.next`: che cosa si annullerebbe adesso.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;
use crate::undo::UndoLabel;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoNextInput {
    pub repository: RepositoryId,
}

impl Operation for UndoNextInput {
    const NAME: &'static str = "undo.next";
    const RISK: Risk = Risk::Read;

    type Output = Option<UndoLabel>;

    async fn run(self, state: &AppState) -> Result<Option<UndoLabel>, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let last = repository
            .undo()
            .last(state.git().await?, repository.layout());
        let last = repository.queue().run(Self::RISK, last).await?;
        Ok(last.map(|step| step.label))
    }
}
