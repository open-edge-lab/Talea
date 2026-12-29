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
        match talk.site.service {
            HostingService::GitHub => github::change_requests::read(talk, project, *number).await,
            HostingService::GitLab => gitlab::change_requests::read(talk, project, *number).await,
        }
    }
}

/// Nome del riferimento in cui un servizio tiene l'ultimo commit di una richiesta, anche se arriva da una copia.
pub fn reference_of_request(service: HostingService, number: u32) -> String {
    match service {
        HostingService::GitHub => format!("refs/pull/{number}/head"),
        HostingService::GitLab => format!("refs/merge-requests/{number}/head"),
    }
}
