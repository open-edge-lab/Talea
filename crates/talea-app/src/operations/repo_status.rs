//! `repo.status`: branch corrente e file modificati di un repository aperto.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk, WorkTreeStatus};
use talea_git::read_status;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoStatusInput {
    pub repository: RepositoryId,
}

impl Operation for RepoStatusInput {
    const NAME: &'static str = "repo.status";
    const RISK: Risk = Risk::Read;

    type Output = WorkTreeStatus;

    async fn run(self, state: &AppState) -> Result<WorkTreeStatus, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.content_git(&repository).await?;
        let read = read_status(&git, repository.layout());
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
