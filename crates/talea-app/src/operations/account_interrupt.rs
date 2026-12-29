//! `account.interrupt`: rinuncia all'accesso cominciato con `account.connect`.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountInterruptInput {}

impl Operation for AccountInterruptInput {
    const NAME: &'static str = "account.interrupt";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    fn run(self, state: &AppState) -> impl Future<Output = Result<(), OperationError>> + Send {
        state.accounts().interrupt();
        std::future::ready(Ok(()))
    }
}
