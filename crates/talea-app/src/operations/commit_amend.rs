//! `commit.amend`: sostituisce l'ultimo commit, con un altro messaggio e ciò che è in stage.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitMessage, OperationError, RepositoryId, Risk};

use crate::changes::{CommitOutcome, NewCommit, commit_changes};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommitAmendInput {
    pub repository: RepositoryId,
    pub message: CommitMessage,
}

impl Operation for CommitAmendInput {
    const NAME: &'static str = "commit.amend";
    const RISK: Risk = Risk::LocalWrite;

    type Output = CommitOutcome;

    async fn run(self, state: &AppState) -> Result<CommitOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        commit_changes(&turn, self.message, NewCommit::Amended).await
    }
}
