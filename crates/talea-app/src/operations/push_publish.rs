//! `push.publish`: invia il branch corrente per la prima volta, dove dice l'utente.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RemotePlace, RepositoryId, Risk};

use crate::operation::Operation;
use crate::pushing::{PushOutcome, publish};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushPublishInput {
    pub repository: RepositoryId,
    pub remote: String,
    /// Nome del branch nel remoto. Può esserci già: allora riceve solo i commit che gli mancano.
    pub name: ReferenceName,
}

impl Operation for PushPublishInput {
    const NAME: &'static str = "push.publish";
    const RISK: Risk = Risk::Remote;

    type Output = PushOutcome;

    async fn run(self, state: &AppState) -> Result<PushOutcome, OperationError> {
        let Self {
            repository,
            remote,
            name,
        } = self;
        publish(state, &repository, RemotePlace { remote, name }, Self::NAME).await
    }
}
