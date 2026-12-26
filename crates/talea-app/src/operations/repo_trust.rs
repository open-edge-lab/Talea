//! `repo.trust`: permette ai programmi di un repository, come hook e filtri, di partire.
//!
//! Vale per quelli che l'utente ha visto: se nel frattempo il repository li ha cambiati la richiesta
//! viene rifiutata, e se li cambia dopo si torna a chiedere.
//!
//! La decisione è dell'utente: non va mai offerta a un LLM (decisioni 0006 e 0008).

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ErrorCode, OperationError, Program, RepositoryId, Risk};

use crate::operation::Operation;
use crate::settings::chosen_by_repository;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoTrustInput {
    pub repository: RepositoryId,
    /// Programmi mostrati all'utente, come li ha descritti `repo.programs`.
    pub programs: Vec<Program>,
}

impl Operation for RepoTrustInput {
    const NAME: &'static str = "repo.trust";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let repository = state.repository(&self.repository).await?;
        let confirmed = chosen_by_repository(&self.programs);
        let current = state.programs(&repository).await?;
        if confirmed != chosen_by_repository(&current) {
            return Err(OperationError::new(
                ErrorCode::ProgramsChanged,
                "the repository no longer has the programs that were confirmed",
            ));
        }
        state.settings().trust(repository.layout(), confirmed).await
    }
}
