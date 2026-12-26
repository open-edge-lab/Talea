//! `editor.list`: editor trovati sul PC, fra cui scegliere quello per i file in conflitto.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, Risk};

use crate::editor::Editor;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorListInput {}

impl Operation for EditorListInput {
    const NAME: &'static str = "editor.list";
    const RISK: Risk = Risk::Read;

    type Output = Vec<Editor>;

    fn run(
        self,
        state: &AppState,
    ) -> impl Future<Output = Result<Vec<Editor>, OperationError>> + Send {
        std::future::ready(Ok(state.editors().found()))
    }
}
