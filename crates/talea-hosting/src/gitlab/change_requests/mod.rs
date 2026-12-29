//! Le merge request di GitLab.

mod details;
mod pipeline;
mod request;
mod target;
mod writing;

use serde::Deserialize;
use serde_json::json;
use talea_core::{ChangeRequest, ChangeRequestList, ProjectPath, ReferenceName};

use self::details::Details;
use self::request::{MergeRequest, Placed};
pub use self::target::read_target;
pub use self::writing::{create, mark_ready, merge, review};
use crate::error::HostingError;
use crate::page::Page;
use crate::talk::Talk;

const SUMMARY: &str = include_str!("../summary.graphql");

#[derive(Debug, Deserialize)]
struct Viewer {
    username: String,
}

pub async fn list(
    talk: Talk<'_>,
    project: &ProjectPath,
) -> Result<ChangeRequestList, HostingError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Data {
        current_user: Option<Viewer>,
        project: Option<Known>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Known {
        repository: Option<Repository>,
        /// Manca se non è un fork, o se il progetto da cui nasce non si può vedere.
        forked_from: Option<Placed>,
        /// Manca se il progetto non ne ammette.
        merge_requests: Option<Counted>,
    }
    #[derive(Deserialize)]
    struct Counted {
        count: u32,
        #[serde(flatten)]
        page: Page<MergeRequest>,
    }
    let query = [include_str!("../change_requests.graphql"), SUMMARY].concat();
    let variables = json!({ "project": project });
    let data: Data = talk.ask(&query, variables).await?;
    let viewer = data.current_user.map(|viewer| viewer.username);
    let found = data.project.ok_or_else(|| missing(project))?;
    let (total, page) = match found.merge_requests {
        Some(Counted { count, page }) => (count, Some(page)),
        None => (0, None),
    };
    let summaries = page.into_iter().flat_map(Page::into_items);
    let summaries =
        summaries.filter_map(|request| request.summary(talk, project, viewer.as_deref()));
    Ok(ChangeRequestList {
        requests: summaries.collect(),
        total,
        usual: found.repository.and_then(|repository| repository.usual()),
        parent: found.forked_from.as_ref().and_then(Placed::project),
    })
}

pub async fn read(
    talk: Talk<'_>,
    project: &ProjectPath,
    number: u32,
) -> Result<ChangeRequest, HostingError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Data {
        current_user: Option<Viewer>,
        project: Option<One>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct One {
        merge_request: Option<Details>,
    }
    let query = [include_str!("../change_request.graphql"), SUMMARY].concat();
    let variables = json!({ "project": project, "number": number.to_string() });
    let data: Data = talk.ask(&query, variables).await?;
    let viewer = data.current_user.map(|viewer| viewer.username);
    let details = data.project.ok_or_else(|| missing(project))?.merge_request;
    let details = details.ok_or_else(|| HostingError::NotFound {
        what: format!("merge request {number}"),
    })?;
    details
        .request(talk, project, viewer.as_deref())
        .ok_or_else(|| HostingError::InvalidAnswer {
            server: talk.site.server.host().to_owned(),
            reason: format!("merge request {number} has an impossible branch or commit"),
        })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    root_ref: Option<String>,
    /// Si chiedono solo per aprire una richiesta.
    #[serde(default)]
    branch_names: Option<Vec<String>>,
}

impl Repository {
    /// Branch in cui di solito si uniscono le richieste.
    fn usual(&self) -> Option<ReferenceName> {
        self.root_ref.clone().and_then(ReferenceName::parse)
    }
}

fn missing(project: &ProjectPath) -> HostingError {
    HostingError::NotFound {
        what: project.to_string(),
    }
}
