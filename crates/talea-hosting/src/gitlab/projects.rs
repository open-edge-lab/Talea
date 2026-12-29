//! I progetti di un account GitLab.

use serde::Deserialize;
use serde_json::json;
use talea_core::ProjectPage;

use crate::error::HostingError;
use crate::page::Page;
use crate::projects::Listed;
use crate::talk::Talk;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    full_path: String,
    description: Option<String>,
    visibility: Option<String>,
    last_activity_at: Option<String>,
}

pub async fn list(talk: Talk<'_>, after: Option<&str>) -> Result<ProjectPage, HostingError> {
    #[derive(Deserialize)]
    struct Data {
        projects: Page<Project>,
    }
    let query = include_str!("projects.graphql");
    let Data { projects } = talk.ask(query, json!({ "after": after })).await?;
    Ok(projects.into_projects(talk.site, |project| Listed {
        path: project.full_path,
        description: project.description,
        // Un progetto `internal` lo vede solo chi ha un account su quel server.
        is_private: project.visibility.as_deref() != Some("public"),
        changed_at: project.last_activity_at,
    }))
}
