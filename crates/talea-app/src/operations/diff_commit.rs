//! `diff.commit`: che cosa ha cambiato un commit in un file.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, FileDifference, OperationError, RepositoryId, Risk};
use talea_git::{ComparedFile, read_commit_difference};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DiffCommitInput {
    pub repository: RepositoryId,
    pub commit: CommitId,
    /// Percorso relativo alla radice, come compare nell'elenco dei file.
    pub path: String,
    /// Nome precedente, se il file è stato rinominato.
    pub previous_path: Option<String>,
}

impl Operation for DiffCommitInput {
    const NAME: &'static str = "diff.commit";
    const RISK: Risk = Risk::Read;

    type Output = FileDifference;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.git().await?;
        let read = read_commit_difference(
            git,
            repository.layout(),
            self.commit,
            ComparedFile {
                path: &self.path,
                previous_path: self.previous_path.as_deref(),
            },
        );
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
