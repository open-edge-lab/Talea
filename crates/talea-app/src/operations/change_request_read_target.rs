//! `change_request.read_target`: in quali branch di un progetto si può proporre qualcosa, e a chi chiedere una revisione.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ProjectPlace, RequestTarget, Risk};
use talea_hosting::ReadRequestTarget;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequestReadTargetInput {
    pub place: ProjectPlace,
}

impl Operation for ChangeRequestReadTargetInput {
    const NAME: &'static str = "change_request.read_target";
    const RISK: Risk = Risk::Read;

    type Output = RequestTarget;

    async fn run(self, state: &AppState) -> Result<RequestTarget, OperationError> {
        let ProjectPlace { server, project } = self.place;
        let reading = ReadRequestTarget { project };
        state.accounts().call(&server, &reading).await
    }
}
