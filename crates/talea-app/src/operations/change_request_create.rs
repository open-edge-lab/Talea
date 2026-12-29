//! `change_request.create`: apre una richiesta di unione. I commit devono essere già nel remoto: li porta
//! `push.branch`.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    CreatedRequest, ErrorCode, OperationError, ProjectPlace, ReferenceName, RepositoryId, Risk,
};
use talea_hosting::CreateChangeRequest;

use crate::operation::Operation;
use crate::requests::HostedProjects;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ChangeRequestCreateInput {
    pub repository: RepositoryId,
    /// Progetto in cui aprirla.
    pub place: ProjectPlace,
    /// Remoto con il branch da unire. Può essere quello di un fork.
    pub remote: ReferenceName,
    /// Nome del branch in quel remoto.
    pub branch: ReferenceName,
    /// Branch del progetto in cui unirlo.
    pub into: ReferenceName,
    pub title: String,
    pub body: String,
    pub is_draft: bool,
    /// Account a cui chiedere una revisione.
    pub reviewers: Vec<String>,
}

impl Operation for ChangeRequestCreateInput {
    const NAME: &'static str = "change_request.create";
    const RISK: Risk = Risk::Remote;

    type Output = CreatedRequest;

    async fn run(self, state: &AppState) -> Result<CreatedRequest, OperationError> {
        let title = self.title.trim();
        if title.is_empty() {
            let detail = "a request needs a title";
            return Err(OperationError::new(
                ErrorCode::OperationInputInvalid,
                detail,
            ));
        }
        let accounts = state.accounts();
        let site = accounts.site(&self.place.server).await?;
        let projects = HostedProjects::read(state, &self.repository).await?;
        let source = projects.project_of(self.remote.as_str(), &site);
        let source = source.ok_or_else(|| {
            let detail = format!("{} does not lead to {}", self.remote, site.server);
            OperationError::new(ErrorCode::ProjectNotFound, detail)
        })?;
        let new = CreateChangeRequest {
            target: self.place.project,
            source,
            branch: self.branch,
            into: self.into,
            title: title.to_owned(),
            body: self.body.trim().to_owned(),
            is_draft: self.is_draft,
            reviewers: self.reviewers,
        };
        accounts.call(&self.place.server, &new).await
    }
}
