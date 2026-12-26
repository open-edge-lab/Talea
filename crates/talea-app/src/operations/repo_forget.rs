//! `repo.forget`: toglie un repository dall'elenco dei recenti, senza toccarne i file.

use std::path::Path;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoForgetInput {
    /// Percorso, come compare nell'elenco.
    pub path: String,
}

impl Operation for RepoForgetInput {
    const NAME: &'static str = "repo.forget";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        // Il servizio web non mostra i repository fuori dalle proprie cartelle, e non li tocca.
        if state.folder_access().allows(Path::new(&self.path)) {
            state.settings().forget(self.path).await?;
        }
        Ok(())
    }
}
