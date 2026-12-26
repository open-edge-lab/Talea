//! `discard.lines`: rinuncia solo ad alcune righe di un file che non sono in stage.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    ChosenLines, DifferenceVersion, OperationError, RepositoryId, RepositoryPath, Risk,
};
use talea_git::{ComparedFile, LineChoice};

use crate::changes::discard_chosen_lines;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiscardLinesInput {
    pub repository: RepositoryId,
    pub path: RepositoryPath,
    pub lines: ChosenLines,
    /// Differenza in cui sono state scelte.
    pub version: DifferenceVersion,
}

impl Operation for DiscardLinesInput {
    const NAME: &'static str = "discard.lines";
    const RISK: Risk = Risk::Destructive;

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
        discard_chosen_lines(&turn, choice).await
    }
}
