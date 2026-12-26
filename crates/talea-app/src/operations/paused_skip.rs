//! `paused.skip`: salta il commit su cui l'operazione in pausa si è fermata.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, PausedOperation, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, skip_paused};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PausedSkipInput {
    pub repository: RepositoryId,
    /// Ciò che l'utente vede in pausa: se nel frattempo è cambiato, la richiesta viene rifiutata.
    pub paused: PausedOperation,
}

impl Operation for PausedSkipInput {
    const NAME: &'static str = "paused.skip";
    const RISK: Risk = Risk::Destructive;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        skip_paused(&turn, &self.paused).await
    }
}
