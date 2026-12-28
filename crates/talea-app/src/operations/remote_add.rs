//! `remote.add`: aggiunge un altro posto in cui si trova il repository.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RemoteAddress, RepositoryId, Risk};

use crate::addresses;
use crate::changes::add_remote;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RemoteAddInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
    #[schemars(with = "String")]
    pub address: RemoteAddress,
}

impl Operation for RemoteAddInput {
    const NAME: &'static str = "remote.add";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let Self {
            repository,
            name,
            address,
        } = self;
        let turn = state.change(&repository).await?;
        let address = addresses::accept(state, address, turn.layout().root()).await?;
        add_remote(&turn, &name, &address).await?;
        drop(turn);
        addresses::approve(state, &repository, &name, &address).await
    }
}
