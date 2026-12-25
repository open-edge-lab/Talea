//! `repo.open`: riconosce il repository di una cartella e lo rende utilizzabile.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, Repository, Risk};
use talea_git::discover_repository;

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
        let folder = state.folder_access().resolve(self.path).await?;
        let repository = discover_repository(state.git().await?, &folder).await?;
        // La cartella chiesta può essere ammessa e la radice del repository no.
        state.folder_access().require(repository.layout.root())?;
        state.repositories().add(repository.clone());
        Ok(repository)
    }
}
