//! `change_request.review`: approva una richiesta, chiede di cambiarla, o ci scrive qualcosa.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, ErrorCode, OperationError, ProjectPlace, ReferenceName, Risk, Verdict};
use talea_hosting::ReviewChangeRequest;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequestReviewInput {
    pub place: ProjectPlace,
    pub number: u32,
    /// Ultimo commit che l'utente ha guardato.
    pub head: CommitId,
    /// Branch in cui va, per quanto ne sa l'utente.
    pub into: ReferenceName,
    pub verdict: Verdict,
    /// Lo legge chiunque può vedere la richiesta. Può essere vuoto solo approvando.
    pub text: String,
}

impl Operation for ChangeRequestReviewInput {
    const NAME: &'static str = "change_request.review";
    const RISK: Risk = Risk::Remote;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let text = self.text.trim();
        if text.is_empty() && self.verdict != Verdict::Approve {
            let detail = "a review needs a text, unless it approves";
            return Err(OperationError::new(
                ErrorCode::OperationInputInvalid,
                detail,
            ));
        }
        let review = ReviewChangeRequest {
            project: self.place.project,
            number: self.number,
            head: self.head,
            into: self.into,
            verdict: self.verdict,
            text: text.to_owned(),
        };
        state.accounts().call(&self.place.server, &review).await
    }
}
