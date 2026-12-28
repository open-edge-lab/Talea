//! `push.delete_tag`: elimina un tag da un remoto, per tutti. Quello locale resta.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::operation::Operation;
use crate::pushing::{RemoteDeletion, delete_tag};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushDeleteTagInput {
    pub repository: RepositoryId,
    /// Se manca è quello a cui invia il branch corrente.
    pub remote: Option<String>,
    pub name: ReferenceName,
}

impl Operation for PushDeleteTagInput {
    const NAME: &'static str = "push.delete_tag";
    const RISK: Risk = Risk::Destructive;

    type Output = RemoteDeletion;

    async fn run(self, state: &AppState) -> Result<RemoteDeletion, OperationError> {
        let remote = self.remote.as_deref();
        delete_tag(state, &self.repository, remote, &self.name, Self::NAME).await
    }
}
