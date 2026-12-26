//! `discard.all`: riporta tutto all'ultimo commit, anche ciò che è in stage.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::changes;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiscardAllInput {
    pub repository: RepositoryId,
}

impl Operation for DiscardAllInput {
    const NAME: &'static str = "discard.all";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        changes::discard_everything(&turn).await
    }
}
