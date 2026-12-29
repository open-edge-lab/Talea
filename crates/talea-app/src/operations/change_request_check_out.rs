//! `change_request.check_out`: passa a un branch con i commit di una richiesta, per provarla.
//!
//! Può averla aperta chiunque: come per ogni branch, nulla di ciò che porta parte prima che l'utente lo approvi.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, ProjectPlace, RepositoryId, Risk};

use crate::changes::LocalChanges;
use crate::operation::Operation;
use crate::requests::{SeenRequest, Tried, try_request};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ChangeRequestCheckOutInput {
    pub repository: RepositoryId,
    pub place: ProjectPlace,
    pub number: u32,
    /// Ultimo commit che l'utente ha visto. Se intanto ce n'è un altro non succede nulla.
    pub head: CommitId,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for ChangeRequestCheckOutInput {
    const NAME: &'static str = "change_request.check_out";
    const RISK: Risk = Risk::Remote;

    type Output = Tried;

    async fn run(self, state: &AppState) -> Result<Tried, OperationError> {
        let request = SeenRequest {
            place: &self.place,
            number: self.number,
            head: self.head,
        };
        let trying = try_request(
            state,
            &self.repository,
            request,
            self.local_changes,
            Self::NAME,
        );
        // In un'allocazione a sé: è grande.
        Box::pin(trying).await
    }
}
