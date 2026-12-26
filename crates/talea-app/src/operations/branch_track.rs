//! `branch.track`: crea il branch locale che segue quello di un remoto, e ci passa.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, LocalChanges, track_branch};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BranchTrackInput {
    pub repository: RepositoryId,
    pub remote: ReferenceName,
    /// Nome del branch nel remoto, e di quello da creare.
    pub name: ReferenceName,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for BranchTrackInput {
    const NAME: &'static str = "branch.track";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let turn = state.change(&self.repository).await?;
        track_branch(&turn, &self.remote, &self.name, self.local_changes).await
    }
}
