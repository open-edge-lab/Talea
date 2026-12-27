//! `pull.merge`: riceve i commit nuovi e li unisce al branch corrente.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, PullWay, RepositoryId, Risk};

use crate::changes::PullOutcome;
use crate::operation::Operation;
use crate::pulling::pull;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PullMergeInput {
    pub repository: RepositoryId,
}

impl Operation for PullMergeInput {
    const NAME: &'static str = "pull.merge";
    const RISK: Risk = Risk::Remote;

    type Output = PullOutcome;

    async fn run(self, state: &AppState) -> Result<PullOutcome, OperationError> {
        pull(state, &self.repository, Some(PullWay::Merge), Self::NAME).await
    }
}
