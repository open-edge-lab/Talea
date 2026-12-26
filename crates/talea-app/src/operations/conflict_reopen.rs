//! `conflict.reopen`: fa tornare in conflitto un file già risolto, per modificarlo a mano.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, RepositoryPath, Risk};

use crate::changes::reopen_for_editing;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConflictReopenInput {
    pub repository: RepositoryId,
    pub path: RepositoryPath,
}

impl Operation for ConflictReopenInput {
    const NAME: &'static str = "conflict.reopen";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        reopen_for_editing(&turn, &self.path).await
    }
}
