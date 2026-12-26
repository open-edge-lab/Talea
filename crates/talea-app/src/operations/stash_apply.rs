//! `stash.apply`: rimette al loro posto delle modifiche, che restano anche da parte.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, apply_kept_stash};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StashApplyInput {
    pub repository: RepositoryId,
    /// Commit in cui git conserva le modifiche.
    pub stash: CommitId,
}

impl Operation for StashApplyInput {
    const NAME: &'static str = "stash.apply";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        apply_kept_stash(&turn, self.stash).await
    }
}
