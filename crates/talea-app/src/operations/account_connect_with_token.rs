//! `account.connect_with_token`: collega un account con un token creato a mano sul sito.
//!
//! Serve per i server aziendali, che non conoscono Talea, e per le organizzazioni che non l'hanno approvata. Come
//! `repo.trust`, la decisione è dell'utente: non va mai offerta a un LLM (decisione 0006).

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    ConnectedAccount, HostingService, OperationError, Risk, SecretText, ServerAddress,
};
use talea_hosting::{Access, HostingSite};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountConnectWithTokenInput {
    pub service: HostingService,
    pub server: ServerAddress,
    pub token: SecretText,
}

impl Operation for AccountConnectWithTokenInput {
    const NAME: &'static str = "account.connect_with_token";
    const RISK: Risk = Risk::Destructive;

    type Output = ConnectedAccount;

    async fn run(self, state: &AppState) -> Result<ConnectedAccount, OperationError> {
        let Self {
            service,
            server,
            token,
        } = self;
        let site = HostingSite { service, server };
        // Incollandolo restano spesso degli spazi.
        let token = SecretText::new(token.reveal().trim());
        let access = Access::personal(token);
        state.accounts().connect(&site, access).await
    }
}
