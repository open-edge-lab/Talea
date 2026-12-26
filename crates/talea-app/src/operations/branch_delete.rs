//! `branch.delete`: elimina un branch locale, se i suoi commit si trovano anche altrove.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::{BranchDeletion, delete_merged_branch};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BranchDeleteInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
}

impl Operation for BranchDeleteInput {
    const NAME: &'static str = "branch.delete";
    const RISK: Risk = Risk::LocalWrite;

    type Output = BranchDeletion;

    async fn run(self, state: &AppState) -> Result<BranchDeletion, OperationError> {
        let turn = state.change(&self.repository).await?;
        delete_merged_branch(&turn, &self.name).await
    }
}
