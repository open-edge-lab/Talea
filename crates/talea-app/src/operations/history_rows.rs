//! `history.rows`: una parte della storia, pronta da disegnare.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::history::{HistoryRows, HistoryView};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryRowsInput {
    pub repository: RepositoryId,
    #[serde(default)]
    pub view: HistoryView,
    /// Prima riga richiesta.
    pub from: usize,
    pub count: usize,
}

/// Righe consegnate al massimo in una volta: molte più di quante ne stiano su uno schermo.
const MOST_ROWS: usize = 1000;

impl Operation for HistoryRowsInput {
    const NAME: &'static str = "history.rows";
    const RISK: Risk = Risk::Read;

    type Output = HistoryRows;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let history = state.history(&self.repository).await?;
        let end = self.from.saturating_add(self.count.min(MOST_ROWS));
        let range = self.from..end;
        let view = self.view;
        history
            .answer(move |loaded| loaded.rows(&view, &range))
            .await
    }
}
