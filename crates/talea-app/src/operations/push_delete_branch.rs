//! `push.delete_branch`: elimina un branch da un remoto, per tutti. Quello locale resta.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, ReferenceName, RepositoryId, Risk};

use crate::operation::Operation;
use crate::pushing::{RemoteDeletion, delete_branch};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushDeleteBranchInput {
    pub repository: RepositoryId,
    pub remote: ReferenceName,
    pub name: ReferenceName,
    /// Commit a cui si trovava quando l'utente ha deciso.
    pub seen: CommitId,
}

impl Operation for PushDeleteBranchInput {
    const NAME: &'static str = "push.delete_branch";
    const RISK: Risk = Risk::Destructive;

    type Output = RemoteDeletion;

    async fn run(self, state: &AppState) -> Result<RemoteDeletion, OperationError> {
        let Self {
            repository,
            remote,
            name,
            seen,
        } = self;
        delete_branch(state, &repository, remote, name, seen, Self::NAME).await
    }
}
