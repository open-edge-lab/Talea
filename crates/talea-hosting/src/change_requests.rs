//! Le richieste di unione di un progetto.

use talea_core::{ChangeRequest, ChangeRequestList, HostingService, ProjectPath};

use crate::error::HostingError;
use crate::talk::{ServiceCall, Talk};
use crate::{github, gitlab};

/// Quelle aperte.
#[derive(Debug, Clone)]
pub struct ListChangeRequests {
    pub project: ProjectPath,
}

impl ServiceCall for ListChangeRequests {
    type Answer = ChangeRequestList;

    async fn make(&self, talk: Talk<'_>) -> Result<ChangeRequestList, HostingError> {
        match talk.site.service {
            HostingService::GitHub => github::change_requests::list(talk, &self.project).await,
            HostingService::GitLab => gitlab::change_requests::list(talk, &self.project).await,
        }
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
        shorten(&mut request.body);
        Ok(request)
    }
}

/// Quanto si legge di una descrizione. GitHub si ferma a 65.000 caratteri, GitLab a un milione: tutto il resto è sul sito.
const LONGEST_BODY: usize = 100_000;

fn shorten(body: &mut String) {
    if let Some((end, _)) = body.char_indices().nth(LONGEST_BODY) {
        body.truncate(end);
        body.push('…');
    }
}
