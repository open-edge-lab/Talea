//! `pull.rebase`: riceve i commit nuovi, e ci riapplica sopra quelli dell'utente.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, PullWay, RepositoryId, Risk};

use crate::changes::PullOutcome;
use crate::operation::Operation;
use crate::pulling::pull;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PullRebaseInput {
    pub repository: RepositoryId,
}

impl Operation for PullRebaseInput {
    const NAME: &'static str = "pull.rebase";
    const RISK: Risk = Risk::Remote;

    type Output = PullOutcome;

    async fn run(self, state: &AppState) -> Result<PullOutcome, OperationError> {
        pull(state, &self.repository, Some(PullWay::Rebase), Self::NAME).await
    }
}
