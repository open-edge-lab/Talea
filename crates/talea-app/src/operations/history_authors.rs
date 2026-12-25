//! `history.authors`: chi ha scritto la storia, da chi ha più commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::history::Loaded;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryAuthorsInput {
    pub repository: RepositoryId,
}

impl Operation for HistoryAuthorsInput {
    const NAME: &'static str = "history.authors";
    const RISK: Risk = Risk::Read;

    type Output = Vec<String>;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let history = state.history(&self.repository).await?;
        history.answer(Loaded::authors).await
    }
}
