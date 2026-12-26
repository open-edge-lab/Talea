//! `conflict.open_editor`: apre un file in conflitto nell'editor dell'utente.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, RepositoryPath, Risk};

use crate::changes::reopen_if_resolved;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConflictOpenEditorInput {
    pub repository: RepositoryId,
    /// Se era già risolto torna in conflitto, con tutte e due le versioni.
    pub path: RepositoryPath,
}

impl Operation for ConflictOpenEditorInput {
    const NAME: &'static str = "conflict.open_editor";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        // Prima l'editor: senza, riaprire il conflitto non servirebbe.
        let editor = state.editor_for(turn.git().reader(), turn.layout()).await?;
        reopen_if_resolved(&turn, &self.path).await?;
        let file = turn.layout().root().join(self.path.as_str());
        // L'editor può metterci un po' ad aprirsi: intanto il repository si può leggere.
        drop(turn);
        editor.open(&file).await
    }
}
