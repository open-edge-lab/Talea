//! `unstage.lines`: toglie dallo stage solo alcune righe di un file.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    ChosenLines, DifferenceVersion, OperationError, RepositoryId, RepositoryPath, Risk,
};
use talea_git::{ComparedFile, LineChoice, unstage_lines};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UnstageLinesInput {
    pub repository: RepositoryId,
    pub path: RepositoryPath,
    /// Nome di prima, se è stato rinominato.
    pub previous_path: Option<RepositoryPath>,
    pub lines: ChosenLines,
    /// Differenza in cui sono state scelte.
    pub version: DifferenceVersion,
}

impl Operation for UnstageLinesInput {
    const NAME: &'static str = "unstage.lines";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let choice = LineChoice {
            file: ComparedFile {
                path: &self.path,
                previous_path: self.previous_path.as_ref(),
            },
            lines: &self.lines,
            version: &self.version,
        };
        let turn = state.change(&self.repository).await?;
        unstage_lines(turn.git(), turn.layout(), choice).await?;
        Ok(())
    }
}
