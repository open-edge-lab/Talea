//! `stage.lines`: mette in stage solo alcune righe di un file.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    ChosenLines, DifferenceVersion, OperationError, RepositoryId, RepositoryPath, Risk,
};
use talea_git::{ComparedFile, LineChoice, stage_lines};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StageLinesInput {
    pub repository: RepositoryId,
    pub path: RepositoryPath,
    pub lines: ChosenLines,
    /// Differenza in cui sono state scelte.
    pub version: DifferenceVersion,
}

impl Operation for StageLinesInput {
    const NAME: &'static str = "stage.lines";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let choice = LineChoice {
            file: ComparedFile {
                path: &self.path,
                previous_path: None,
            },
            lines: &self.lines,
            version: &self.version,
        };
        let turn = state.change(&self.repository).await?;
        stage_lines(turn.git(), turn.layout(), choice).await?;
        Ok(())
    }
}
