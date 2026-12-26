//! `unstage.files`: toglie dei file dallo stage, senza cambiarli.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ChosenFiles, OperationError, RepositoryId, Risk};
use talea_git::unstage_files;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnstageFilesInput {
    pub repository: RepositoryId,
    /// Di un file rinominato vanno indicati entrambi i nomi.
    pub files: ChosenFiles,
}

impl Operation for UnstageFilesInput {
    const NAME: &'static str = "unstage.files";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let repository = state.repository(&self.repository).await?;
        let git = state.changing_git(&repository).await?;
        let work = unstage_files(&git, repository.layout(), &self.files);
        Ok(repository.queue().run(Self::RISK, work).await?)
    }
}
