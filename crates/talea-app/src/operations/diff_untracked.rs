//! `diff.untracked`: contenuto di un file che git non conosce ancora.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{FileDifference, OperationError, RepositoryId, RepositoryPath, Risk};
use talea_git::read_untracked_file;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffUntrackedInput {
    pub repository: RepositoryId,
    /// Percorso relativo alla radice, come compare nell'elenco dei file.
    pub path: RepositoryPath,
}

impl Operation for DiffUntrackedInput {
    const NAME: &'static str = "diff.untracked";
    const RISK: Risk = Risk::Read;

    type Output = FileDifference;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let read = read_untracked_file(repository.layout(), &self.path);
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
