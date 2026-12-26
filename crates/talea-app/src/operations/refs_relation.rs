//! `refs.relation`: quanto il branch corrente si è allontanato da un altro.
//!
//! Serve per proporre solo ciò che ha senso: unirlo, avanzare fino a lui, o niente se contiene già tutto.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{AnyBranch, OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefsRelationInput {
    pub repository: RepositoryId,
    pub branch: AnyBranch,
}

/// Distanza fra il branch corrente e un altro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BranchRelation {
    /// Commit presenti solo in quello corrente.
    pub ahead: usize,
    /// Commit presenti solo nell'altro.
    pub behind: usize,
}

impl Operation for RefsRelationInput {
    const NAME: &'static str = "refs.relation";
    const RISK: Risk = Risk::Read;

    /// Niente se uno dei due non ha commit.
    type Output = Option<BranchRelation>;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let history = state.history(&self.repository).await?;
        let branch = self.branch;
        history.answer(move |loaded| loaded.relation(&branch)).await
    }
}
