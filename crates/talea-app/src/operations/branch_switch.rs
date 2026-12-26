//! `branch.switch`: passa a un branch locale.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, LocalChanges, switch_branch};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BranchSwitchInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for BranchSwitchInput {
    const NAME: &'static str = "branch.switch";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        switch_branch(&turn, &self.name, self.local_changes).await
    }
}
