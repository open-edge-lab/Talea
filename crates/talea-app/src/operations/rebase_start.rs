//! `rebase.start`: fa partire il branch corrente da un altro, riapplicandovi sopra i propri commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{AnyBranch, OperationError, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, LocalChanges, rebase_onto};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RebaseStartInput {
    pub repository: RepositoryId,
    pub onto: AnyBranch,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for RebaseStartInput {
    const NAME: &'static str = "rebase.start";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        rebase_onto(&turn, &self.onto, self.local_changes).await
    }
}
