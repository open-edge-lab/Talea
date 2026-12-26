//! `identity.read`: nome ed email con cui verrebbero firmati i commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{KnownIdentity, OperationError, RepositoryId, Risk};
use talea_git::read_identity;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdentityReadInput {
    pub repository: RepositoryId,
}

impl Operation for IdentityReadInput {
    const NAME: &'static str = "identity.read";
    const RISK: Risk = Risk::Read;

    type Output = KnownIdentity;

    async fn run(self, state: &AppState) -> Result<KnownIdentity, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let read = read_identity(state.git().await?, repository.layout());
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
