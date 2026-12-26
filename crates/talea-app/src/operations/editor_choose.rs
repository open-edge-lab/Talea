//! `editor.choose`: ricorda l'editor con cui aprire i file in conflitto.
//!
//! Vale se quello scelto in git non c'è, o si apre solo in un terminale. Si sceglie fra quelli trovati sul
//! PC: un comando qualsiasi permetterebbe a chi usa un'interfaccia di avviare ciò che vuole.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, Risk};

use crate::editor::KnownEditor;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorChooseInput {
    pub editor: KnownEditor,
}

impl Operation for EditorChooseInput {
    const NAME: &'static str = "editor.choose";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        state.settings().choose_editor(self.editor).await
    }
}
