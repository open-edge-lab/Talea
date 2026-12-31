//! `conflict.read`: un file in conflitto, diviso dove le due versioni si scontrano.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ConflictContent, OperationError, RepositoryId, RepositoryPath, Risk};
use talea_git::read_conflict_content;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConflictReadInput {
    pub repository: RepositoryId,
    pub path: RepositoryPath,
}

impl Operation for ConflictReadInput {
    const NAME: &'static str = "conflict.read";
    const RISK: Risk = Risk::Read;

    type Output = ConflictContent;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.git().await?;
        let read = Box::pin(read_conflict_content(git, repository.layout(), &self.path));
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
