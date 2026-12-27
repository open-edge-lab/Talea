//! `network.read`: il lavoro in rete in corso in un repository, a che punto è e che cosa chiede.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::network::NetworkActivity;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkReadInput {
    pub repository: RepositoryId,
}

impl Operation for NetworkReadInput {
    const NAME: &'static str = "network.read";
    const RISK: Risk = Risk::Read;

    /// Manca se non c'è nulla in corso.
    type Output = Option<NetworkActivity>;

    /// Non avvia nessun comando: si può chiedere spesso.
    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        Ok(repository.network().activity())
    }
}
