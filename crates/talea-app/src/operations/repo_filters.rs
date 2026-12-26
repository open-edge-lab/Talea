//! `repo.filters`: programmi da cui dipende il contenuto di alcuni file, come Git LFS.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{FilterCommand, OperationError, RepositoryId, RepositoryPath, Risk};
use talea_git::uses_filters;

use crate::operation::Operation;
use crate::settings::chosen_by_repository;
use crate::state::AppState;

/// Bastano pochi file per sapere se c'è un filtro in gioco.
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
    /// Vero se uno dei file indicati passa da un filtro.
    pub is_needed: bool,
    /// Tutti i comandi che i filtri possono avviare, prima quelli scelti dal repository. Non dipendono
    /// dai file indicati: con la fiducia dell'utente può partire ognuno di loro.
    pub commands: Vec<FilterCommand>,
}

impl Operation for RepoFiltersInput {
    const NAME: &'static str = "repo.filters";
    const RISK: Risk = Risk::Read;

    type Output = FilterUse;

    async fn run(self, state: &AppState) -> Result<FilterUse, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let layout = repository.layout();
        let commands = state.filter_commands(&repository).await?;
        let seen = state.settings().trusted_commands(layout).await?;
        // Un nome che porta fuori dal repository non è un suo file.
        let paths = self.paths.into_iter().take(MOST_PATHS);
        let paths: Vec<_> = paths.filter_map(RepositoryPath::parse).collect();
        let read = uses_filters(state.git().await?, layout, &commands, &paths);
        Ok(FilterUse {
            is_trusted: seen.is_some_and(|seen| seen == chosen_by_repository(&commands)),
            is_needed: repository.queue().run(Self::RISK, read).await?,
            commands,
        })
    }
}
