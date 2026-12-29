//! Un progetto in cui aprire una pull request.

use serde::Deserialize;
use serde_json::json;
use talea_core::{ReferenceName, RequestTarget};

use super::{Viewer, missing};
use crate::error::HostingError;
use crate::github::Actor;
use crate::page::Page;
use crate::talk::Talk;
use crate::writing_requests::ReadRequestTarget;

/// Chi può chiedere una revisione. Per aprire una richiesta basta poter leggere.
const CAN_ASK: [&str; 5] = ["ADMIN", "MAINTAIN", "WRITE", "TRIAGE", "TRIAGE_PLUS"];

#[derive(Debug, Deserialize)]
struct Data {
    viewer: Viewer,
    repository: Option<Repository>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    viewer_permission: Option<String>,
    default_branch_ref: Option<Branch>,
    refs: Option<Page<Branch>>,
    assignable_users: Option<Page<Actor>>,
}

#[derive(Debug, Deserialize)]
struct Branch {
    name: String,
}

pub async fn read_target(
    talk: Talk<'_>,
    ReadRequestTarget { project }: &ReadRequestTarget,
) -> Result<RequestTarget, HostingError> {
    let query = [
        include_str!("../request_target.graphql"),
        include_str!("../someone.graphql"),
    ];
    let variables = json!({ "owner": project.owner(), "name": project.name() });
    let Data { viewer, repository } = talk.ask(&query.concat(), variables).await?;
    let repository = repository.ok_or_else(|| missing(project))?;
    let permission = repository.viewer_permission.unwrap_or_default();
    let can_ask = CAN_ASK.contains(&permission.as_str());
    let people = repository.assignable_users.filter(|_| can_ask);
    let people = people.into_iter().flat_map(Page::into_items);
    // Non si può chiedere una revisione a sé stessi.
    let others = people.filter(|person| person.login != viewer.login);
    let branches = repository.refs.into_iter().flat_map(Page::into_items);
    Ok(RequestTarget {
        usual: repository
            .default_branch_ref
            .and_then(|branch| ReferenceName::parse(branch.name)),
        branches: branches
            .filter_map(|branch| ReferenceName::parse(branch.name))
            .collect(),
        reviewers: others.map(|person| person.person(talk)).collect(),
    })
}
