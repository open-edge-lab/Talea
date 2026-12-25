//! `commit.line_counts`: righe cambiate in ogni file di un commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, LineCount, OperationError, RepositoryId, Risk};
use talea_git::read_commit_line_counts;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommitLineCountsInput {
    pub repository: RepositoryId,
    pub commit: CommitId,
}

impl Operation for CommitLineCountsInput {
    const NAME: &'static str = "commit.line_counts";
    const RISK: Risk = Risk::Read;

    type Output = Vec<LineCount>;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.git().await?;
        let read = read_commit_line_counts(git, repository.layout(), self.commit);
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
