//! `conflict.write`: risolve un conflitto con un testo composto dall'utente.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ConflictVersion, OperationError, RepositoryId, RepositoryPath, Risk};
use talea_git::ComposedText;

use crate::changes::resolve_as_composed;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConflictWriteInput {
    pub repository: RepositoryId,
    pub path: RepositoryPath,
    /// Il file intero, con i suoi fine riga.
    pub text: String,
    /// Quella letta con `conflict.read`: se da allora è cambiato qualcosa non si scrive nulla.
    pub version: ConflictVersion,
}

impl Operation for ConflictWriteInput {
    const NAME: &'static str = "conflict.write";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        let composed = ComposedText {
            text: &self.text,
            version: &self.version,
        };
        resolve_as_composed(&turn, &self.path, composed).await
    }
}
