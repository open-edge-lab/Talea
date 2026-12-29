//! I progetti di un account GitHub.

use serde::Deserialize;
use serde_json::json;
use talea_core::ProjectPage;

use crate::error::HostingError;
use crate::page::Page;
use crate::projects::Listed;
use crate::talk::Talk;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    name_with_owner: String,
    description: Option<String>,
    is_private: bool,
    pushed_at: Option<String>,
}

pub async fn list(talk: Talk<'_>, after: Option<&str>) -> Result<ProjectPage, HostingError> {
    #[derive(Deserialize)]
    struct Data {
        viewer: Viewer,
    }
    #[derive(Deserialize)]
    struct Viewer {
        repositories: Page<Repository>,
    }
    let query = include_str!("projects.graphql");
    let Data { viewer } = talk.ask(query, json!({ "after": after })).await?;
    Ok(viewer
        .repositories
        .into_projects(talk.site, |repository| Listed {
            path: repository.name_with_owner,
            description: repository.description,
            is_private: repository.is_private,
            changed_at: repository.pushed_at,
        }))
}
