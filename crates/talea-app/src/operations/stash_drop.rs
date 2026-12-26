//! `stash.drop`: elimina delle modifiche messe da parte.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::changes::drop_kept_stash;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StashDropInput {
    pub repository: RepositoryId,
    /// Commit in cui git conserva le modifiche.
    pub stash: CommitId,
}

impl Operation for StashDropInput {
    const NAME: &'static str = "stash.drop";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        drop_kept_stash(&turn, self.stash).await
    }
}
