//! `stage.files`: mette in stage dei file così come sono adesso.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ChosenFiles, OperationError, RepositoryId, Risk};
use talea_git::stage_files;

use crate::changes::refuse_open_conflicts;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StageFilesInput {
    pub repository: RepositoryId,
    /// Anche nuovi o eliminati.
    pub files: ChosenFiles,
}

impl Operation for StageFilesInput {
    const NAME: &'static str = "stage.files";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        refuse_open_conflicts(&turn, &self.files).await?;
        Ok(stage_files(turn.git(), turn.layout(), &self.files).await?)
    }
}
