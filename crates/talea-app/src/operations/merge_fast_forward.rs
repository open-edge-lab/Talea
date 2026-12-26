//! `merge.fast_forward`: porta il branch corrente dove si trova un altro, se ne è la continuazione.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{AnyBranch, OperationError, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, LocalChanges, fast_forward_to};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MergeFastForwardInput {
    pub repository: RepositoryId,
    pub branch: AnyBranch,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for MergeFastForwardInput {
    const NAME: &'static str = "merge.fast_forward";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        fast_forward_to(&turn, &self.branch, self.local_changes).await
    }
}
