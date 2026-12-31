//! `repo.open`: riconosce il repository di una cartella e lo rende utilizzabile.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ErrorCode, OperationError, Repository, Risk};
use talea_git::{discover_repository, return_moved_files};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoOpenInput {
    /// Percorso completo della cartella del repository o di una sua sottocartella.
    pub path: PathBuf,
}

impl Operation for RepoOpenInput {
    const NAME: &'static str = "repo.open";
    const RISK: Risk = Risk::Read;

    type Output = Repository;

    async fn run(self, state: &AppState) -> Result<Repository, OperationError> {
        let access = state.folder_access();
        let folder = access.resolve(self.path).await?;
        let layout = discover_repository(state.git().await?, &folder).await?;
        // La cartella chiesta può essere ammessa e quelle del repository no: la radice sta più in
        // alto e `.git` può essere un file che porta altrove.
        let layout = access.resolve_layout(layout).await?;
        let repository = Repository::new(layout).ok_or_else(|| {
            OperationError::new(
                ErrorCode::PathNotFound,
                "the repository path is not valid Unicode",
            )
        })?;
        // Talea può essere stata chiusa mentre ne sostituiva qualcuno: non devono sembrare eliminati.
        return_moved_files(&repository.layout, state.journal());
        state.repositories().add(repository.clone());
        if let Err(error) = state.settings().remember(&repository).await {
            // Il repository è aperto comunque: mancherà solo dall'elenco dei recenti.
            tracing::warn!(%error, "the recent repositories were not updated");
        }
        Ok(repository)
    }
}
