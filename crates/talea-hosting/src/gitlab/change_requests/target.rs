//! Un progetto in cui aprire una merge request.

use serde::Deserialize;
use serde_json::json;
use talea_core::{ReferenceName, RequestTarget};

use super::{Viewer, missing};
use crate::error::HostingError;
use crate::gitlab::User;
use crate::page::Page;
use crate::talk::Talk;
use crate::writing_requests::ReadRequestTarget;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Data {
    current_user: Option<Viewer>,
    project: Option<Project>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    /// Manca se chi guarda non può leggere il codice.
    repository: Option<Repository>,
    /// Manca se chi guarda non può sapere chi ci lavora.
    project_members: Option<Page<Member>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    root_ref: Option<String>,
    branch_names: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct Member {
    user: Option<User>,
}

pub async fn read_target(
    talk: Talk<'_>,
    ReadRequestTarget { project }: &ReadRequestTarget,
) -> Result<RequestTarget, HostingError> {
    let query = include_str!("../request_target.graphql");
    let data: Data = talk.ask(query, json!({ "project": project })).await?;
    let found = data.project.ok_or_else(|| missing(project))?;
    let repository = found.repository;
    let usual = repository.as_ref().and_then(|it| it.root_ref.clone());
    let branches = repository.and_then(|repository| repository.branch_names);
    let viewer = data.current_user.map(|viewer| viewer.username);
    let members = found.project_members.into_iter();
    let members = members.flat_map(Page::into_items);
    let mut reviewers = Vec::new();
    for person in members.filter_map(|member| member.user) {
        // Chi sta anche in un gruppo del progetto compare due volte.
        let person = person.person(talk);
        if Some(&person.login) != viewer.as_ref() && !reviewers.contains(&person) {
            reviewers.push(person);
        }
    }
    Ok(RequestTarget {
        usual: usual.and_then(ReferenceName::parse),
        branches: branches
            .into_iter()
            .flatten()
            .filter_map(ReferenceName::parse)
            .collect(),
        reviewers,
    })
}
