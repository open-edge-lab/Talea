//! `change_request.merge`: unisce una richiesta nel servizio, per tutti. Non si può annullare: va confermata.
//!
//! I branch e i file di questo computer non cambiano, e il branch unito resta: lo elimina `push.delete_branch`.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, MergeWay, OperationError, ProjectPlace, ReferenceName, Risk};
use talea_hosting::MergeChangeRequest;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequestMergeInput {
    pub place: ProjectPlace,
    pub number: u32,
    /// Ultimo commit che l'utente ha guardato: se ne è arrivato un altro non si unisce nulla.
    pub head: CommitId,
    /// Branch in cui l'utente ha visto che va: chi l'ha aperta può averlo cambiato.
    pub into: ReferenceName,
    pub way: MergeWay,
}

impl Operation for ChangeRequestMergeInput {
    const NAME: &'static str = "change_request.merge";
    const RISK: Risk = Risk::Destructive;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let merge = MergeChangeRequest {
            project: self.place.project,
            number: self.number,
            head: self.head,
            into: self.into,
            way: self.way,
        };
        state.accounts().call(&self.place.server, &merge).await
    }
}
