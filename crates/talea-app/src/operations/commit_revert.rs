//! `commit.revert`: crea un commit che toglie le modifiche di un altro.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, RepositoryId, Risk};
use talea_git::Pick;

use crate::changes::{ChangeOutcome, LocalChanges, pick_commit};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CommitRevertInput {
    pub repository: RepositoryId,
    pub commit: CommitId,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for CommitRevertInput {
    const NAME: &'static str = "commit.revert";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        pick_commit(&turn, self.commit, Pick::Opposite, self.local_changes).await
    }
}
