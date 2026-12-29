//! Le pull request di GitHub.

mod checks;
mod details;
mod request;
mod target;
mod writing;

use serde::Deserialize;
use serde_json::json;
use talea_core::{ChangeRequest, ChangeRequestList, ProjectPath, ReferenceName};

use self::details::Rules;
use self::request::{Named, PullRequest};
pub use self::target::read_target;
pub use self::writing::{create, mark_ready, merge, review};
use crate::error::HostingError;
use crate::page::Page;
use crate::talk::Talk;

const SUMMARY: &str = concat!(
    include_str!("../summary.graphql"),
    include_str!("../someone.graphql")
);

#[derive(Debug, Deserialize)]
struct Viewer {
    login: String,
}

pub async fn list(
    talk: Talk<'_>,
    project: &ProjectPath,
) -> Result<ChangeRequestList, HostingError> {
    #[derive(Deserialize)]
    struct Data {
        viewer: Viewer,
        repository: Option<Repository>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Repository {
        default_branch_ref: Option<Branch>,
        /// Manca se non è un fork, o se il progetto da cui nasce non si può vedere.
        parent: Option<Named>,
        pull_requests: Counted,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Counted {
        total_count: u32,
        #[serde(flatten)]
        page: Page<PullRequest>,
    }
    let query = [include_str!("../change_requests.graphql"), SUMMARY].concat();
    let variables = json!({ "owner": project.owner(), "name": project.name() });
    let Data { viewer, repository } = talk.ask(&query, variables).await?;
    let repository = repository.ok_or_else(|| missing(project))?;
    let requests = repository.pull_requests;
    let summaries = requests.page.into_items();
    let summaries = summaries.filter_map(|request| request.summary(talk, project, &viewer.login));
    Ok(ChangeRequestList {
        requests: summaries.collect(),
        total: requests.total_count,
        usual: repository.default_branch_ref.and_then(Branch::name),
        parent: repository.parent.as_ref().and_then(Named::project),
    })
}

pub async fn read(
    talk: Talk<'_>,
    project: &ProjectPath,
    number: u32,
) -> Result<ChangeRequest, HostingError> {
    #[derive(Deserialize)]
    struct Data {
        viewer: Viewer,
        repository: Option<Rules>,
    }
    let query = [include_str!("../change_request.graphql"), SUMMARY].concat();
    let variables = json!({ "owner": project.owner(), "name": project.name(), "number": number });
    let Data { viewer, repository } = talk.ask(&query, variables).await?;
    let mut rules = repository.ok_or_else(|| missing(project))?;
    let details = rules.pull_request.take();
    let details = details.ok_or_else(|| HostingError::NotFound {
        what: format!("pull request {number}"),
    })?;
    details
        .request(talk, project, &viewer.login, &rules)
        .ok_or_else(|| HostingError::InvalidAnswer {
            server: talk.site.server.host().to_owned(),
            reason: format!("pull request {number} has an impossible branch or commit"),
        })
}

#[derive(Debug, Deserialize)]
struct Branch {
    name: String,
}

impl Branch {
    fn name(self) -> Option<ReferenceName> {
        ReferenceName::parse(self.name)
    }
}

fn missing(project: &ProjectPath) -> HostingError {
    HostingError::NotFound {
        what: project.to_string(),
    }
}
