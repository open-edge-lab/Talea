//! `account.connect`: chiede il codice con cui collegare un account, da scrivere sul sito.
//!
//! Come `repo.trust`, la decisione è dell'utente: non va mai offerta a un LLM (decisione 0006).

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{HostingService, OperationError, Risk};

use crate::accounts::SignInOffer;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountConnectInput {
    pub service: HostingService,
}

impl Operation for AccountConnectInput {
    const NAME: &'static str = "account.connect";
    const RISK: Risk = Risk::Destructive;

    type Output = SignInOffer;

    async fn run(self, state: &AppState) -> Result<SignInOffer, OperationError> {
        state.accounts().offer(self.service).await
    }
}
