//! `conflict.resolve`: segna come risolto un file in conflitto, con ciò che contiene adesso.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, RepositoryPath, Risk};

use crate::changes::resolve_as_edited;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConflictResolveInput {
    pub repository: RepositoryId,
    pub path: RepositoryPath,
}

impl Operation for ConflictResolveInput {
    const NAME: &'static str = "conflict.resolve";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        resolve_as_edited(&turn, &self.path).await
    }
}
