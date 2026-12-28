//! `network.interrupt`: ferma il lavoro in rete in corso.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkInterruptInput {
    /// Se manca, è quello che si sta clonando.
    pub repository: Option<RepositoryId>,
}

impl Operation for NetworkInterruptInput {
    const NAME: &'static str = "network.interrupt";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    /// Se intanto è finito, non cambia nulla.
    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let network = state.transferring(self.repository.as_ref()).await?;
        if self.repository.is_none() {
            state.cloning().stop();
        }
        if let Some(network) = network {
            network.interrupt();
        }
        Ok(())
    }
}
