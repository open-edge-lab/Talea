//! `repo.trust`: permette ai filtri di un repository, come Git LFS, di avviare i loro programmi.
//!
//! La decisione è dell'utente: non va mai offerta a un LLM (decisioni 0006 e 0008).

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoTrustInput {
    pub repository: RepositoryId,
}

impl Operation for RepoTrustInput {
    const NAME: &'static str = "repo.trust";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let repository = state.repository(&self.repository).await?;
        state
            .settings()
            .set_trusted(repository.layout(), true)
            .await
    }
}
