//! `branch.delete_unmerged`: elimina un branch locale, con i commit che si trovano soltanto lì.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::delete_branch;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BranchDeleteUnmergedInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
}

impl Operation for BranchDeleteUnmergedInput {
    const NAME: &'static str = "branch.delete_unmerged";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        delete_branch(&turn, &self.name).await
    }
}
