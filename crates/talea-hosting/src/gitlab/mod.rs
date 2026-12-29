//! GitLab, per come risponde in GraphQL e in REST.

pub mod change_requests;
pub mod projects;

use serde::Deserialize;
use serde_json::json;
use talea_core::{CommitId, Person};

use crate::error::HostingError;
use crate::people::Repeated;
use crate::talk::Talk;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    username: String,
    name: Option<String>,
    avatar_url: Option<String>,
}

impl User {
    pub fn person(self, talk: Talk<'_>) -> Person {
        let picture = self.avatar_url;
        Person {
            login: self.username,
            name: self.name.filter(|name| !name.trim().is_empty()),
            picture: picture.and_then(|address| talk.pictures.recognize(talk.site, &address)),
        }
    }
}

pub async fn read_viewer(talk: Talk<'_>) -> Result<Person, HostingError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Data {
        /// Manca se il server non ha riconosciuto nessuno.
        current_user: Option<User>,
    }
    let query = include_str!("viewer.graphql");
    let Data { current_user } = talk.ask(query, json!({})).await?;
    let user = current_user.ok_or_else(|| HostingError::AccountNotAccepted {
        server: talk.site.server.host().to_owned(),
    })?;
    Ok(user.person(talk))
}

/// Chi ha scritto dei commit. Nella risposta ognuno ha il nome che gli dà `commits`.
pub fn question_about_authors(commits: &[(String, CommitId)]) -> String {
    let question = Repeated {
        start: "query Authors($project: ID!",
        kind: "String!",
        around: [
            "  project(fullPath: $project) {\n    repository {\n",
            "    }\n  }\n",
        ],
    };
    question.about(commits, |name| {
        format!("      {name}: commit(ref: ${name}) {{ author {{ avatarUrl }} }}\n")
    })
}
