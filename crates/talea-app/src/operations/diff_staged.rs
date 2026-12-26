//! `diff.staged`: che cosa entrerà nel prossimo commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{FileDifference, OperationError, RepositoryId, RepositoryPath, Risk};
use talea_git::{ComparedFile, read_staged_difference};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DiffStagedInput {
    pub repository: RepositoryId,
    /// Percorso relativo alla radice, come compare nell'elenco dei file.
    pub path: RepositoryPath,
    /// Nome precedente, se il file è stato rinominato.
    pub previous_path: Option<RepositoryPath>,
}

impl Operation for DiffStagedInput {
    const NAME: &'static str = "diff.staged";
    const RISK: Risk = Risk::Read;

    type Output = FileDifference;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.git().await?;
        let read = read_staged_difference(
            git,
            repository.layout(),
            ComparedFile {
                path: &self.path,
                previous_path: self.previous_path.as_ref(),
            },
        );
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
