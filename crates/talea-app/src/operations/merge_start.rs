//! `merge.start`: unisce un branch in quello corrente con un commit di unione.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{AnyBranch, OperationError, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, LocalChanges, merge_branch};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MergeStartInput {
    pub repository: RepositoryId,
    pub branch: AnyBranch,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for MergeStartInput {
    const NAME: &'static str = "merge.start";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        merge_branch(&turn, &self.branch, self.local_changes).await
    }
}
