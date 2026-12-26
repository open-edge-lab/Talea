//! `diff.conflicted`: un file in conflitto rispetto alla versione del branch corrente.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{FileDifference, OperationError, RepositoryId, RepositoryPath, Risk};
use talea_git::read_conflicted_difference;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffConflictedInput {
    pub repository: RepositoryId,
    /// Percorso relativo alla radice, come compare nell'elenco dei file.
    pub path: RepositoryPath,
}

impl Operation for DiffConflictedInput {
    const NAME: &'static str = "diff.conflicted";
    const RISK: Risk = Risk::Read;

    type Output = FileDifference;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.content_git(&repository).await?;
        let read = read_conflicted_difference(&git, repository.layout(), &self.path);
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
