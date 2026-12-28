//! `repo.clone`: scarica un repository in una cartella nuova, e lo apre.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RemoteAddress, Risk};

use crate::cloning::{Cloned, clone_repository};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoCloneInput {
    pub address: RemoteAddress,
    /// Percorso completo della cartella da creare. Può esserci già, se è vuota.
    pub folder: PathBuf,
}

impl Operation for RepoCloneInput {
    const NAME: &'static str = "repo.clone";
    const RISK: Risk = Risk::Remote;

    type Output = Cloned;

    async fn run(self, state: &AppState) -> Result<Cloned, OperationError> {
        clone_repository(state, &self.address, self.folder, Self::NAME).await
    }
}
