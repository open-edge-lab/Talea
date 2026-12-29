//! Le persone di un servizio.

use talea_core::{HostingService, Person};

use crate::error::HostingError;
use crate::talk::{ServiceCall, Talk};
use crate::{github, gitlab};

/// Di chi è l'account.
#[derive(Debug, Clone, Copy)]
pub struct ReadViewer;

impl ServiceCall for ReadViewer {
    type Answer = Person;

    async fn make(&self, talk: Talk<'_>) -> Result<Person, HostingError> {
        match talk.site.service {
            HostingService::GitHub => github::read_viewer(talk).await,
            HostingService::GitLab => gitlab::read_viewer(talk).await,
        }
    }
}
