//! `discard.files`: rinuncia alle modifiche di alcuni file che non sono in stage.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ChosenFiles, OperationError, RepositoryId, Risk};

use crate::changes;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiscardFilesInput {
    pub repository: RepositoryId,
    /// Tornano alla versione in stage. Quelli che git non conosce finiscono nel cestino.
    pub files: ChosenFiles,
}

impl Operation for DiscardFilesInput {
    const NAME: &'static str = "discard.files";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        changes::discard_files(&turn, &self.files).await
    }
}
