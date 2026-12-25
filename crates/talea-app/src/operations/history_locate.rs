//! `history.locate`: in quale riga si trova un commit.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::history::HistoryView;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryLocateInput {
    pub repository: RepositoryId,
    #[serde(default)]
    pub view: HistoryView,
    pub commit: CommitId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct HistoryPlace {
    /// Storia a cui si riferisce la riga.
    pub revision: u64,
    /// Assente se la vista non mostra il commit.
    pub row: Option<usize>,
}

impl Operation for HistoryLocateInput {
    const NAME: &'static str = "history.locate";
    const RISK: Risk = Risk::Read;

    type Output = HistoryPlace;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let history = state.history(&self.repository).await?;
        let Self { view, commit, .. } = self;
        history
            .answer(move |loaded| loaded.locate(&view, commit))
            .await
    }
}
