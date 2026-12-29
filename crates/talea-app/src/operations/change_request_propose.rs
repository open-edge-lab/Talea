//! `change_request.propose`: titolo e testo di una richiesta nuova, ricavati dai commit di un branch.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ProjectPlace, ReferenceName, RepositoryId, Risk};

use crate::operation::Operation;
use crate::requests::{Proposal, propose};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequestProposeInput {
    pub repository: RepositoryId,
    /// Progetto in cui aprirla.
    pub place: ProjectPlace,
    /// Branch locale da proporre.
    pub branch: ReferenceName,
    /// Branch del progetto in cui andrebbe unito.
    pub into: ReferenceName,
}

impl Operation for ChangeRequestProposeInput {
    const NAME: &'static str = "change_request.propose";
    const RISK: Risk = Risk::Read;

    type Output = Proposal;

    async fn run(self, state: &AppState) -> Result<Proposal, OperationError> {
        let branches = (&self.branch, &self.into);
        propose(state, &self.repository, &self.place, branches).await
    }
}
