//! `account.await`: aspetta che l'utente confermi sul sito il codice di `account.connect`, e collega l'account.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, Risk};

use crate::accounts::SignInOutcome;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountAwaitInput {
    /// Quello che l'utente ha visto.
    pub code: String,
}

impl Operation for AccountAwaitInput {
    const NAME: &'static str = "account.await";
    const RISK: Risk = Risk::Destructive;

    type Output = SignInOutcome;

    async fn run(self, state: &AppState) -> Result<SignInOutcome, OperationError> {
        state.accounts().await_answer(&self.code).await
    }
}
