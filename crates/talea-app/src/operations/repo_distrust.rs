//! `repo.distrust`: torna a tenere spenti i filtri di un repository.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoDistrustInput {
    pub repository: RepositoryId,
}

impl Operation for RepoDistrustInput {
    const NAME: &'static str = "repo.distrust";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let repository = state.repository(&self.repository).await?;
        state
            .settings()
            .set_trusted(repository.layout(), false)
            .await
    }
}
