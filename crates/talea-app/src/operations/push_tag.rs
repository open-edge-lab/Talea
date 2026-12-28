//! `push.tag`: invia un tag a un remoto.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::operation::Operation;
use crate::pushing::{TagPushOutcome, push_tag};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushTagInput {
    pub repository: RepositoryId,
    /// Se manca è quello a cui invia il branch corrente.
    pub remote: Option<String>,
    pub name: ReferenceName,
}

impl Operation for PushTagInput {
    const NAME: &'static str = "push.tag";
    const RISK: Risk = Risk::Remote;

    type Output = TagPushOutcome;

    async fn run(self, state: &AppState) -> Result<TagPushOutcome, OperationError> {
        let remote = self.remote.as_deref();
        push_tag(state, &self.repository, remote, &self.name, Self::NAME).await
    }
}
