//! `branch.rename`: cambia nome a un branch locale.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::rename_branch;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BranchRenameInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
    pub new_name: ReferenceName,
}

impl Operation for BranchRenameInput {
    const NAME: &'static str = "branch.rename";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        rename_branch(&turn, &self.name, &self.new_name).await
    }
}
