//! `refs.distances`: quanto ogni branch si è allontanato da quello che segue.

use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::history::Loaded;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefsDistancesInput {
    pub repository: RepositoryId,
}

/// Distanza di un branch locale. I branch che non ne seguono uno esistente non compaiono.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BranchDistance {
    pub branch: String,
    /// Commit presenti solo nel branch.
    pub ahead: usize,
    /// Commit presenti solo in quello seguito.
    pub behind: usize,
}

impl Operation for RefsDistancesInput {
    const NAME: &'static str = "refs.distances";
    const RISK: Risk = Risk::Read;

    type Output = Vec<BranchDistance>;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let history = state.history(&self.repository).await?;
        history.answer(Loaded::distances).await
    }
}
