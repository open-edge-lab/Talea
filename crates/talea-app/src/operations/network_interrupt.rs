//! `network.interrupt`: ferma il lavoro in rete in corso.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkInterruptInput {
    pub repository: RepositoryId,
}

impl Operation for NetworkInterruptInput {
    const NAME: &'static str = "network.interrupt";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    /// Se intanto è finito, non cambia nulla.
    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let repository = state.repository(&self.repository).await?;
        repository.network().interrupt();
        Ok(())
    }
}
