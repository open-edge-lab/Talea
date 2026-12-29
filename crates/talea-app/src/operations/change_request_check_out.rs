//! `change_request.check_out`: passa al branch di una richiesta, per provarla.
//!
//! Può averla aperta chiunque: come per ogni branch, nulla di ciò che porta parte prima che l'utente lo approvi.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ProjectPlace, RepositoryId, Risk};

use crate::changes::{ChangeOutcome, LocalChanges};
use crate::operation::Operation;
use crate::requests::try_request;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ChangeRequestCheckOutInput {
    pub repository: RepositoryId,
    pub place: ProjectPlace,
    pub number: u32,
    /// Che cosa fare se delle modifiche locali sono d'intralcio.
    pub local_changes: LocalChanges,
}

impl Operation for ChangeRequestCheckOutInput {
    const NAME: &'static str = "change_request.check_out";
    const RISK: Risk = Risk::Remote;

    type Output = ChangeOutcome;

    async fn run(self, state: &AppState) -> Result<ChangeOutcome, OperationError> {
        let request = (&self.place, self.number);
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
