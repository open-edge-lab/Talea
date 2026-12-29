//! Una pull request, per com'è in un elenco.

use serde::Deserialize;
use talea_core::{
    ChangeRequestSummary, ChecksState, CommitId, HostingService, ProjectPath, ReferenceName,
    RequestSource, Reviewer,
};

use super::checks::{Committed, Rollup};
use crate::github::Actor;
use crate::moment::seconds;
use crate::page::Page;
use crate::talk::Talk;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    number: u32,
    title: String,
    is_draft: bool,
    created_at: String,
    /// Manca se l'account è stato eliminato.
    pub author: Option<Actor>,
    head_ref_name: String,
    head_ref_oid: String,
    is_cross_repository: bool,
    head_repository: Option<Named>,
    base_ref_name: String,
    review_requests: Option<Page<Requested>>,
    commits: Page<Committed>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    name_with_owner: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Requested {
    /// Manca se l'account non può sapere chi è.
    requested_reviewer: Option<Asked>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "__typename")]
pub enum Asked {
    User(Actor),
    Bot(Actor),
    Team {
        team: String,
    },
    #[serde(other)]
    Other,
}

impl Named {
    pub fn project(&self) -> Option<ProjectPath> {
        ProjectPath::parse(HostingService::GitHub, &self.name_with_owner)
    }
}

impl PullRequest {
    /// Niente se un branch o un commit hanno un nome che git non accetterebbe.
    pub fn summary(
        self,
        talk: Talk<'_>,
        project: &ProjectPath,
        viewer: &str,
    ) -> Option<ChangeRequestSummary> {
        let checks = self.rollup().map_or(ChecksState::None, Rollup::state);
        let is_waiting_for_me = self.asked().any(|asked| asked.login() == Some(viewer));
        let source = match self.head_repository {
            _ if !self.is_cross_repository => RequestSource::SameProject,
            Some(source) if project.is_same_as(&source.name_with_owner) => {
                RequestSource::SameProject
            }
            source => match source.as_ref().and_then(Named::project) {
                Some(project) => RequestSource::Fork { project },
                None => RequestSource::Unknown,
            },
        };
        Some(ChangeRequestSummary {
            number: self.number,
            title: self.title,
            author: self.author.map(|author| author.person(talk)),
            created_at: seconds(&self.created_at),
            branch: ReferenceName::parse(self.head_ref_name)?,
            source,
            into: ReferenceName::parse(self.base_ref_name)?,
            head: CommitId::parse(&self.head_ref_oid)?,
            is_draft: self.is_draft,
            checks,
            is_waiting_for_me,
        })
    }

    pub fn rollup(&self) -> Option<&Rollup> {
        let last = self.commits.items().next()?;
        last.commit.status_check_rollup.as_ref()
    }

    pub fn asked(&self) -> impl Iterator<Item = &Asked> {
        let requested = self.review_requests.iter().flat_map(Page::items);
        requested.filter_map(|requested| requested.requested_reviewer.as_ref())
    }
}

impl Asked {
    pub fn login(&self) -> Option<&str> {
        match self {
            Self::User(actor) | Self::Bot(actor) => Some(&actor.login),
            Self::Team { .. } | Self::Other => None,
        }
    }

    pub fn reviewer(&self, talk: Talk<'_>) -> Option<Reviewer> {
        match self {
            Self::User(actor) | Self::Bot(actor) => Some(Reviewer::Person {
                person: actor.clone().person(talk),
            }),
            Self::Team { team } => Some(Reviewer::Team { name: team.clone() }),
            Self::Other => None,
        }
    }
}
