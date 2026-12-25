//! `refs.list`: branch, tag, modifiche messe da parte e cartelle di lavoro.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, References, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefsListInput {
    pub repository: RepositoryId,
}

impl Operation for RefsListInput {
    const NAME: &'static str = "refs.list";
    const RISK: Risk = Risk::Read;

    type Output = References;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let source = state.history_source(&repository).await?;
        // Riferimenti nuovi possono portare a commit nuovi: la storia li segue da sola.
        let references = repository.history().refresh(source).await?;
        Ok(References::clone(&references))
    }
}
