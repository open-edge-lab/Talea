//! `worktree.remove`: elimina un'altra cartella di lavoro dello stesso repository, se non ha modifiche.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::changes::remove_linked_folder;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorktreeRemoveInput {
    pub repository: RepositoryId,
    /// Percorso come compare nell'elenco dei riferimenti.
    pub folder: PathBuf,
}

impl Operation for WorktreeRemoveInput {
    const NAME: &'static str = "worktree.remove";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        // Solo un controllo: git la conosce con il nome che ha nell'elenco.
        state.folder_access().resolve(self.folder.clone()).await?;
        let turn = state.change(&self.repository).await?;
        remove_linked_folder(&turn, &self.folder).await
    }
}
