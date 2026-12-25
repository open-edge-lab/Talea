//! `commit.files`: file cambiati da un commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, FileChange, OperationError, RepositoryId, Risk};
use talea_git::read_commit_files;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommitFilesInput {
    pub repository: RepositoryId,
    pub commit: CommitId,
}

impl Operation for CommitFilesInput {
    const NAME: &'static str = "commit.files";
    const RISK: Risk = Risk::Read;

    type Output = Vec<FileChange>;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.git().await?;
        let read = read_commit_files(git, repository.layout(), self.commit);
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
