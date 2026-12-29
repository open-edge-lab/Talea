//! Le richieste di unione di un progetto.

use talea_core::{ChangeRequest, ChangeRequestList, HostingService, ProjectPath};

use crate::error::HostingError;
use crate::talk::{ServiceCall, Talk};
use crate::texts::Shorten;
use crate::{github, gitlab};

/// Quelle aperte.
#[derive(Debug, Clone)]
pub struct ListChangeRequests {
    pub project: ProjectPath,
}

impl ServiceCall for ListChangeRequests {
    type Answer = ChangeRequestList;

    async fn make(&self, talk: Talk<'_>) -> Result<ChangeRequestList, HostingError> {
        let listed = match talk.site.service {
            HostingService::GitHub => github::change_requests::list(talk, &self.project).await,
            HostingService::GitLab => gitlab::change_requests::list(talk, &self.project).await,
        };
        let mut listed = listed?;
        listed.requests.iter_mut().for_each(Shorten::shorten);
        Ok(listed)
    }
}

/// Una sola, con tutto ciò che se ne sa.
#[derive(Debug, Clone)]
pub struct ReadChangeRequest {
    pub project: ProjectPath,
    pub number: u32,
}

impl ServiceCall for ReadChangeRequest {
    type Answer = ChangeRequest;

    async fn make(&self, talk: Talk<'_>) -> Result<ChangeRequest, HostingError> {
        let Self { project, number } = self;
        let read = match talk.site.service {
            HostingService::GitHub => github::change_requests::read(talk, project, *number).await,
            HostingService::GitLab => gitlab::change_requests::read(talk, project, *number).await,
        };
        let mut request = read?;
        request.shorten();
        Ok(request)
    }
}
