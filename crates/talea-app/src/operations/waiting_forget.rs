//! `waiting.forget`: smette di proporre le modifiche rimaste indietro. Lo stash che le contiene resta.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::changes::forget_left_behind;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitingForgetInput {
    pub repository: RepositoryId,
    pub stash: CommitId,
}

impl Operation for WaitingForgetInput {
    const NAME: &'static str = "waiting.forget";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        forget_left_behind(turn.layout(), self.stash);
        Ok(())
    }
}
