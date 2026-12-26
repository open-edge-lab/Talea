//! `paused.continue`: conclude l'operazione in pausa, con i conflitti ormai risolti.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, PausedOperation, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, continue_paused};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PausedContinueInput {
    pub repository: RepositoryId,
    /// Ciò che l'utente vede in pausa: se nel frattempo è cambiato, la richiesta viene rifiutata.
    pub paused: PausedOperation,
}

impl Operation for PausedContinueInput {
    const NAME: &'static str = "paused.continue";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        continue_paused(&turn, &self.paused).await
    }
}
