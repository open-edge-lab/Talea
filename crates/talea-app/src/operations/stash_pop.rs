//! `stash.pop`: rimette al loro posto delle modifiche e le toglie dall'elenco.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, pop_kept_stash};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StashPopInput {
    pub repository: RepositoryId,
    /// Commit in cui git conserva le modifiche.
    pub stash: CommitId,
}

impl Operation for StashPopInput {
    const NAME: &'static str = "stash.pop";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        pop_kept_stash(&turn, self.stash).await
    }
}
