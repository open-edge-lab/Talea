//! `repo.filters`: programmi da cui dipende il contenuto di alcuni file, come Git LFS.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{OperationError, RepositoryId, Risk};
use talea_git::read_filters_of;

use crate::operation::Operation;
use crate::state::AppState;

/// Bastano pochi file per sapere quali filtri sono in gioco.
const MOST_PATHS: usize = 1000;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoFiltersInput {
    pub repository: RepositoryId,
    /// Percorsi relativi alla radice. Contano solo i primi mille.
    pub paths: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FilterUse {
    /// Vero se l'utente si fida del repository: i filtri sono attivi. Altrimenti restano spenti, e
    /// un file che ne ha bisogno può sembrare modificato anche se non lo è.
    pub is_trusted: bool,
    /// Filtri usati dai file indicati.
    pub names: Vec<String>,
}

impl Operation for RepoFiltersInput {
    const NAME: &'static str = "repo.filters";
    const RISK: Risk = Risk::Read;

    type Output = FilterUse;

    async fn run(mut self, state: &AppState) -> Result<FilterUse, OperationError> {
        self.paths.truncate(MOST_PATHS);
        let repository = state.repository(&self.repository).await?;
        let read = read_filters_of(state.git().await?, repository.layout(), &self.paths);
        Ok(FilterUse {
            names: repository.queue().run(Self::RISK, read).await?,
            is_trusted: state.settings().is_trusted(repository.layout()).await?,
        })
    }
}
