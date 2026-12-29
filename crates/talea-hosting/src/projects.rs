//! I progetti su cui un account può lavorare.

use talea_core::{HostingService, Project, ProjectPage, ProjectPath};

use crate::error::HostingError;
use crate::moment::seconds;
use crate::page::Page;
use crate::site::HostingSite;
use crate::talk::{ServiceCall, Talk};
use crate::texts::Shorten;
use crate::{github, gitlab};

/// Una parte dell'elenco, dal progetto su cui si è lavorato per ultimo.
#[derive(Debug, Clone)]
pub struct ListProjects {
    /// Ciò che ha detto la parte prima. Manca per la prima.
    pub after: Option<String>,
}

impl ServiceCall for ListProjects {
    type Answer = ProjectPage;

    async fn make(&self, talk: Talk<'_>) -> Result<ProjectPage, HostingError> {
        let after = self.after.as_deref();
        let listed = match talk.site.service {
            HostingService::GitHub => github::projects::list(talk, after).await,
            HostingService::GitLab => gitlab::projects::list(talk, after).await,
        };
        let mut page = listed?;
        page.projects.iter_mut().for_each(Shorten::shorten);
        Ok(page)
    }
}

/// Un progetto, per come lo descrive un servizio.
#[derive(Debug)]
pub(crate) struct Listed {
    pub path: String,
    pub description: Option<String>,
    pub is_private: bool,
    pub changed_at: Option<String>,
}

impl<T> Page<T> {
    pub(crate) fn into_projects(
        self,
        site: &HostingSite,
        describe: impl Fn(T) -> Listed,
    ) -> ProjectPage {
        let next = self.next();
        let projects = self.into_items().filter_map(|item| {
            let listed = describe(item);
            // Un nome che i servizi non ammettono non può portare a un indirizzo.
            let path = ProjectPath::parse(site.service, &listed.path)?;
            let description = listed.description.unwrap_or_default();
            Some(Project {
                address: site.clone_address(&path),
                path,
                description: description.trim().to_owned(),
                is_private: listed.is_private,
                changed_at: listed.changed_at.as_deref().and_then(seconds),
            })
        });
        ProjectPage {
            projects: projects.collect(),
            next,
        }
    }
}
