//! `branch.reset_hard`: riporta il branch corrente a un commit e scarta le modifiche locali.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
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

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HardReset {
    /// File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
    pub kept_in_trash: Vec<String>,
}

impl Operation for BranchResetHardInput {
    const NAME: &'static str = "branch.reset_hard";
    const RISK: Risk = Risk::Destructive;

    type Output = HardReset;

    async fn run(self, state: &AppState) -> Result<HardReset, OperationError> {
        let turn = state.change(&self.repository).await?;
        let kept_in_trash = reset_to_and_discard(&turn, self.commit).await?;
        Ok(HardReset { kept_in_trash })
    }
}
