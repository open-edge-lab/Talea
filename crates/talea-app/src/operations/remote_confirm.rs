//! `remote.confirm`: l'utente ha visto a quali indirizzi va ciò che invia a un remoto, e gli vanno bene.
//!
//! Come `repo.trust`, la decisione è sua: non va mai offerta a un LLM (decisione 0006).

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::network::ChosenRemote;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RemoteConfirmInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
    /// Gli indirizzi mostrati all'utente, come li ha descritti `remote.list`.
    pub sends_to: Vec<String>,
}

impl Operation for RemoteConfirmInput {
    const NAME: &'static str = "remote.confirm";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let name = Some(self.name.as_str());
        let remote = ChosenRemote::find(state, &self.repository, name).await?;
        remote.confirm(state, &self.sends_to).await
    }
}
