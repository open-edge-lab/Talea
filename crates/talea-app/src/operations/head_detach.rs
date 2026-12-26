//! `head.detach`: passa a un commit, senza branch.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, LocalChanges, detach_head};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct HeadDetachInput {
    pub repository: RepositoryId,
    pub commit: CommitId,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for HeadDetachInput {
    const NAME: &'static str = "head.detach";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        detach_head(&turn, self.commit, self.local_changes).await
    }
}
