//! `pull.start`: riceve i commit nuovi e li unisce come vuole la configurazione di git, o con un'unione.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::changes::{PullOutcome, WantedPull};
use crate::operation::Operation;
use crate::pulling::pull;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PullStartInput {
    pub repository: RepositoryId,
}

impl Operation for PullStartInput {
    const NAME: &'static str = "pull.start";
    const RISK: Risk = Risk::Remote;

    type Output = PullOutcome;

    async fn run(self, state: &AppState) -> Result<PullOutcome, OperationError> {
        pull(state, &self.repository, WantedPull::default(), Self::NAME).await
    }
}
