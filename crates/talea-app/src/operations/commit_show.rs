//! `commit.show`: messaggio, autore e genitori di un commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitDetails, CommitId, OperationError, RepositoryId, Risk};
use talea_git::read_commit;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommitShowInput {
    pub repository: RepositoryId,
    pub commit: CommitId,
}

impl Operation for CommitShowInput {
    const NAME: &'static str = "commit.show";
    const RISK: Risk = Risk::Read;

    type Output = CommitDetails;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.git().await?;
        let read = read_commit(git, repository.layout(), self.commit);
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
