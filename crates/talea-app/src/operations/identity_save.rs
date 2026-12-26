//! `identity.save`: decide nome ed email con cui firmare i commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{Identity, IdentityScope, OperationError, RepositoryId, Risk};
use talea_git::save_identity;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdentitySaveInput {
    pub repository: RepositoryId,
    pub identity: Identity,
    pub scope: IdentityScope,
}

impl Operation for IdentitySaveInput {
    const NAME: &'static str = "identity.save";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        save_identity(turn.git(), turn.layout(), &self.identity, self.scope).await?;
        Ok(())
    }
}
