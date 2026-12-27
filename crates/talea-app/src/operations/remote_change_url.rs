//! `remote.change_url`: cambia l'indirizzo di un remoto.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RemoteAddress, RepositoryId, Risk};

use crate::changes::change_remote_url;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RemoteChangeUrlInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
    #[schemars(with = "String")]
    pub address: RemoteAddress,
}

impl Operation for RemoteChangeUrlInput {
    const NAME: &'static str = "remote.change_url";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        change_remote_url(&turn, &self.name, &self.address).await
    }
}
