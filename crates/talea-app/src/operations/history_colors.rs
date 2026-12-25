//! `history.colors`: colore della linea su cui si trova ogni branch.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{OperationError, RepositoryId, Risk};

use crate::history::HistoryView;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryColorsInput {
    pub repository: RepositoryId,
    #[serde(default)]
    pub view: HistoryView,
}

#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BranchColor {
    /// Nome completo del branch, per esempio `refs/heads/main`.
    pub branch: String,
    /// Stesso numero usato nelle righe della storia.
    pub color: u8,
}

impl Operation for HistoryColorsInput {
    const NAME: &'static str = "history.colors";
    const RISK: Risk = Risk::Read;

    /// Mancano i branch che la vista non mostra.
    type Output = Vec<BranchColor>;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let history = state.history(&self.repository).await?;
        history
            .answer(move |loaded| loaded.colors(&self.view))
            .await
    }
}
