//! `page.open`: apre nel browser una pagina di un servizio.
//!
//! Chi la chiede dice quale, non dove: l'indirizzo lo compone il motore.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ErrorCode, OperationError, ProjectPlace, Risk, ServerAddress};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageOpenInput {
    pub page: Page,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Page {
    /// Dove scrivere il codice dell'accesso in corso.
    SignIn,
    /// Dove si vedono i permessi dati a Talea, e si chiede a un'organizzazione di approvarla.
    Permissions { server: ServerAddress },
    /// Una richiesta di unione, con tutto ciò che Talea non mostra.
    ChangeRequest { place: ProjectPlace, number: u32 },
}

impl Operation for PageOpenInput {
    const NAME: &'static str = "page.open";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let address = match self.page {
            Page::SignIn => state.accounts().sign_in_page(),
            Page::Permissions { server } => state.accounts().permissions_page(&server),
            Page::ChangeRequest { place, number } => {
                let site = state.accounts().site(&place.server).await?;
                Some(site.request_page(&place.project, number))
            }
        };
        let address = address.ok_or_else(|| {
            let detail = "there is no such page";
            OperationError::new(ErrorCode::BrowserNotOpened, detail)
        })?;
        state.browser().open(address).await
    }
}
