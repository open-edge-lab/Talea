//! `branch.create`: crea un branch su un commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, LocalChanges, StartOfBranch, create_branch};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BranchCreateInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
    pub start: CommitId,
    /// Se passare subito al nuovo branch, e che cosa fare delle modifiche locali. Assente se si resta dove
    /// si è.
    pub switch: Option<LocalChanges>,
}

impl Operation for BranchCreateInput {
    const NAME: &'static str = "branch.create";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        let start = StartOfBranch {
            commit: self.start,
            switch: self.switch,
        };
        create_branch(&turn, &self.name, start).await
    }
}
