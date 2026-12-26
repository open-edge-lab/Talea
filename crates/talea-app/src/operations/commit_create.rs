//! `commit.create`: registra in un commit ciò che è in stage.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitMessage, OperationError, RepositoryId, RepositoryPath, Risk};

use crate::changes::{CommitOutcome, NewCommit, commit_changes};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommitCreateInput {
    pub repository: RepositoryId,
    pub message: CommitMessage,
    /// File da mettere in stage prima, solo se lo stage è vuoto. Se poi il commit non riesce, lo stage
    /// torna vuoto.
    pub files: Vec<RepositoryPath>,
}

impl Operation for CommitCreateInput {
    const NAME: &'static str = "commit.create";
    const RISK: Risk = Risk::LocalWrite;

    type Output = CommitOutcome;

    async fn run(self, state: &AppState) -> Result<CommitOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        let new = NewCommit::Next { files: self.files };
        commit_changes(&turn, self.message, new).await
    }
}
