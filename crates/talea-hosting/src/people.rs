//! Le persone di un servizio.

use talea_core::{HostingService, Person};

use crate::error::HostingError;
use crate::talk::Talk;
use crate::{github, gitlab};

/// Di chi è l'account.
pub async fn read_viewer(talk: Talk<'_>) -> Result<Person, HostingError> {
    match talk.site.service {
        HostingService::GitHub => github::read_viewer(talk).await,
        HostingService::GitLab => gitlab::read_viewer(talk).await,
    }
}
