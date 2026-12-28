//! `push.branch`: invia i commit nuovi del branch corrente dove vanno di solito.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::pushing::{PushOutcome, push_branch};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushBranchInput {
    pub repository: RepositoryId,
    /// Vero per inviare anche i tag di quei commit, se hanno un messaggio.
    pub with_tags: bool,
}

impl Operation for PushBranchInput {
    const NAME: &'static str = "push.branch";
    const RISK: Risk = Risk::Remote;

    type Output = PushOutcome;

    async fn run(self, state: &AppState) -> Result<PushOutcome, OperationError> {
        push_branch(state, &self.repository, self.with_tags, Self::NAME).await
    }
}
