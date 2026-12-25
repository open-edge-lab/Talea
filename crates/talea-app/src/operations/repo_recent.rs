//! `repo.recent`: repository aperti di recente, dall'ultimo.

use std::path::Path;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, Risk};

use crate::operation::Operation;
use crate::settings::RecentRepository;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepoRecentInput {}

impl Operation for RepoRecentInput {
    const NAME: &'static str = "repo.recent";
    const RISK: Risk = Risk::Read;

    type Output = Vec<RecentRepository>;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let mut recent = state.settings().recent().await?;
        // Quelli aperti dalla finestra possono stare fuori dalle cartelle permesse al servizio web.
        recent.retain(|recent| state.folder_access().allows(Path::new(&recent.path)));
        Ok(recent)
    }
}
