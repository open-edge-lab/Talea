//! `history.find`: quali righe corrispondono a una ricerca.

use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::history::{HistoryQuery, HistoryView};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryFindInput {
    pub repository: RepositoryId,
    #[serde(default)]
    pub view: HistoryView,
    pub query: HistoryQuery,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct HistoryMatches {
    /// Storia a cui si riferiscono le righe.
    pub revision: u64,
    /// Righe trovate, dall'alto.
    pub rows: Vec<usize>,
}

impl Operation for HistoryFindInput {
    const NAME: &'static str = "history.find";
    const RISK: Risk = Risk::Read;

    type Output = HistoryMatches;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let history = state.history(&self.repository).await?;
        let Self { view, query, .. } = self;
        history
            .answer(move |loaded| loaded.find(&view, &query))
            .await
    }
}
