//! `conflict.choose`: risolve un conflitto con la versione di una delle due parti, dove si scontrano.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ConflictSide, OperationError, RepositoryId, RepositoryPath, Risk};

use crate::changes::choose_version;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConflictChooseInput {
    pub repository: RepositoryId,
    pub path: RepositoryPath,
    pub side: ConflictSide,
}

impl Operation for ConflictChooseInput {
    const NAME: &'static str = "conflict.choose";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        choose_version(&turn, &self.path, self.side).await
    }
}
