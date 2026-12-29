//! `account.list`: gli account collegati, e se si possono ancora usare.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ConnectedAccount, OperationError, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountListInput {}

impl Operation for AccountListInput {
    const NAME: &'static str = "account.list";
    const RISK: Risk = Risk::Read;

    /// Dal primo collegato.
    type Output = Vec<ConnectedAccount>;

    async fn run(self, state: &AppState) -> Result<Vec<ConnectedAccount>, OperationError> {
        state.accounts().list().await
    }
}
