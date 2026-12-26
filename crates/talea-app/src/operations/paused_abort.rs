//! `paused.abort`: abbandona l'operazione in pausa e rimette tutto com'era prima.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, PausedOperation, RepositoryId, Risk};

use crate::changes::{Abandonment, abandon_paused};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PausedAbortInput {
    pub repository: RepositoryId,
    /// Ciò che l'utente vede in pausa: se nel frattempo è cambiato, la richiesta viene rifiutata.
    pub paused: PausedOperation,
}

impl Operation for PausedAbortInput {
    const NAME: &'static str = "paused.abort";
    const RISK: Risk = Risk::Destructive;

    type Output = Abandonment;

    async fn run(self, state: &AppState) -> Result<Abandonment, OperationError> {
        let turn = state.change(&self.repository).await?;
        abandon_paused(&turn, &self.paused).await
    }
}
