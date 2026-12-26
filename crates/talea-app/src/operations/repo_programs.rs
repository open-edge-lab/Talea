//! `repo.programs`: programmi che git può avviare lavorando su un repository, come hook e filtri.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{OperationError, Program, RepositoryId, RepositoryPath, Risk};
use talea_git::uses_filters;

use crate::operation::Operation;
use crate::settings::Approvals;
use crate::state::AppState;

/// Bastano pochi file per sapere se c'è un filtro in gioco.
const MOST_PATHS: usize = 1000;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoProgramsInput {
    pub repository: RepositoryId,
    /// Percorsi relativi alla radice, per sapere se passano da un filtro. Contano solo i primi mille.
    pub paths: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProgramUse {
    /// Vero se l'utente si fida del repository: i suoi programmi possono partire. Altrimenti il
    /// repository si può solo leggere, e un file che passa da un filtro può sembrare modificato anche
    /// se non lo è.
    pub is_trusted: bool,
    /// Vero se uno dei file indicati passa da un filtro.
    pub uses_filters: bool,
    /// Tutti i programmi, prima quelli scelti dal repository. Non dipendono dai file indicati: con la
    /// fiducia dell'utente può partire ognuno di loro.
    pub programs: Vec<Program>,
}

impl Operation for RepoProgramsInput {
    const NAME: &'static str = "repo.programs";
    const RISK: Risk = Risk::Read;

    type Output = ProgramUse;

    async fn run(self, state: &AppState) -> Result<ProgramUse, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let layout = repository.layout();
        let programs = state.programs(&repository).await?;
        let approvals = state.settings().approvals(layout).await?;
        let needed = Approvals::needed_for(&programs);
        // Un nome che porta fuori dal repository non è un suo file.
        let paths = self.paths.into_iter().take(MOST_PATHS);
        let paths: Vec<_> = paths.filter_map(RepositoryPath::parse).collect();
        let read = uses_filters(state.git().await?, layout, &programs, &paths);
        Ok(ProgramUse {
            is_trusted: approvals.is_some_and(|approvals| approvals.cover(&needed)),
            uses_filters: repository.queue().run(Self::RISK, read).await?,
            programs,
        })
    }
}
