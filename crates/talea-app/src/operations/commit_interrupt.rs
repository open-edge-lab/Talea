//! `commit.interrupt`: ferma il commit in corso, per esempio se un hook impiega troppo.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommitInterruptInput {
    pub repository: RepositoryId,
}

impl Operation for CommitInterruptInput {
    const NAME: &'static str = "commit.interrupt";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    /// Non aspetta il proprio turno: è del commit da fermare. Se intanto è finito, non cambia nulla.
    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        state.repository(&self.repository).await?.interrupt();
        Ok(())
    }
}
