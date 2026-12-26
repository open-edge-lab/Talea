//! `branch.reset`: riporta il branch corrente a un commit. I file restano come sono.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::changes::reset_to;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BranchResetInput {
    pub repository: RepositoryId,
    pub commit: CommitId,
}

impl Operation for BranchResetInput {
    const NAME: &'static str = "branch.reset";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        reset_to(&turn, self.commit).await
    }
}
