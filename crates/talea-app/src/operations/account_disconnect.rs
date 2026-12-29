//! `account.disconnect`: dimentica un account, e toglie il suo permesso dal portachiavi.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, Risk, ServerAddress};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountDisconnectInput {
    pub server: ServerAddress,
}

impl Operation for AccountDisconnectInput {
    const NAME: &'static str = "account.disconnect";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        state.accounts().disconnect(self.server).await
    }
}
