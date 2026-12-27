//! `remote.remove`: dimentica un remoto. Lì non cambia nulla.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::remove_remote;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RemoteRemoveInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
}

impl Operation for RemoteRemoveInput {
    const NAME: &'static str = "remote.remove";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        remove_remote(&turn, &self.name).await
    }
}
