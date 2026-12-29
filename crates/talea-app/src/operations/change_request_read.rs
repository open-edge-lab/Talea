//! `change_request.read`: tutto ciò che si sa di una richiesta di unione.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{ChangeRequest, OperationError, ProjectPlace, ReferenceName, RepositoryId, Risk};
use talea_hosting::ReadChangeRequest;

use crate::operation::Operation;
use crate::requests::HostedProjects;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequestReadInput {
    pub repository: RepositoryId,
    pub place: ProjectPlace,
    pub number: u32,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReadRequest {
    pub request: ChangeRequest,
    /// Branch locale in cui la si prova. Può non esserci ancora.
    pub local_branch: ReferenceName,
}

impl Operation for ChangeRequestReadInput {
    const NAME: &'static str = "change_request.read";
    const RISK: Risk = Risk::Read;

    type Output = ReadRequest;

    async fn run(self, state: &AppState) -> Result<ReadRequest, OperationError> {
        let Self { place, number, .. } = self;
        let accounts = state.accounts();
        let site = accounts.site(&place.server).await?;
        let project = place.project.clone();
        let reading = ReadChangeRequest { project, number };
        let (projects, request) = tokio::try_join!(
            HostedProjects::read(state, &self.repository),
            accounts.call(&place.server, &reading),
        )?;
        let hosted = projects.at(site.service, &place);
        let trial = projects.trial_branch(&hosted, &request.summary).await?;
        Ok(ReadRequest {
            local_branch: trial.name,
            request,
        })
    }
}
