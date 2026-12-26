//! `diff.unstaged`: modifiche a un file non ancora in stage.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{FileDifference, OperationError, RepositoryId, RepositoryPath, Risk};
use talea_git::read_unstaged_difference;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffUnstagedInput {
    pub repository: RepositoryId,
    /// Percorso relativo alla radice, come compare nell'elenco dei file.
    pub path: RepositoryPath,
}

impl Operation for DiffUnstagedInput {
    const NAME: &'static str = "diff.unstaged";
    const RISK: Risk = Risk::Read;

    type Output = FileDifference;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.content_git(&repository).await?;
        let read = read_unstaged_difference(&git, repository.layout(), &self.path);
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
