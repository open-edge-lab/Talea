//! `change_request.mark_ready`: dice che una bozza è pronta da rivedere.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ProjectPlace, Risk};
use talea_hosting::MarkRequestReady;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequestMarkReadyInput {
    pub place: ProjectPlace,
    pub number: u32,
}

impl Operation for ChangeRequestMarkReadyInput {
    const NAME: &'static str = "change_request.mark_ready";
    const RISK: Risk = Risk::Remote;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let Self { place, number } = self;
        let ProjectPlace { server, project } = place;
        let marking = MarkRequestReady { project, number };
        state.accounts().call(&server, &marking).await
    }
}
