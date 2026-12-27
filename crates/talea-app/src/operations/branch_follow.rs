//! `branch.follow`: sceglie il branch remoto da cui un branch locale riceve, o nessuno.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{AnyBranch, OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::follow_branch;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BranchFollowInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
    pub followed: Option<AnyBranch>,
}

impl Operation for BranchFollowInput {
    const NAME: &'static str = "branch.follow";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        follow_branch(&turn, &self.name, self.followed.as_ref()).await
    }
}
