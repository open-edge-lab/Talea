//! `branch.reset_hard`: riporta il branch corrente a un commit e scarta le modifiche locali.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::changes::reset_to_and_discard;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BranchResetHardInput {
    pub repository: RepositoryId,
    pub commit: CommitId,
}

impl Operation for BranchResetHardInput {
    const NAME: &'static str = "branch.reset_hard";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        reset_to_and_discard(&turn, self.commit).await
    }
}
