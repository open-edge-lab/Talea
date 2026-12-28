//! `push.read_deleted`: che cosa sparirebbe eliminando un branch da un remoto.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{AnyBranch, OperationError, ReferenceName, RepositoryId, Risk};

use crate::operation::Operation;
use crate::pushing::{DeletedBranch, read_deleted};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushReadDeletedInput {
    pub repository: RepositoryId,
    pub remote: ReferenceName,
    pub name: ReferenceName,
}

impl Operation for PushReadDeletedInput {
    const NAME: &'static str = "push.read_deleted";
    const RISK: Risk = Risk::Read;

    type Output = DeletedBranch;

    async fn run(self, state: &AppState) -> Result<DeletedBranch, OperationError> {
        let Self {
            repository,
            remote,
            name,
        } = self;
        let branch = AnyBranch::Remote {
            remote: remote.clone(),
            name,
        };
        read_deleted(state, &repository, &branch, &remote).await
    }
}
