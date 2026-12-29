//! GitHub, per come risponde in GraphQL.

pub mod change_requests;
pub mod projects;

use serde::Deserialize;
use serde_json::json;
use talea_core::Person;

use crate::error::HostingError;
use crate::talk::Talk;

/// Chi ha un account. Di un'app o di un'organizzazione non si conosce il nome.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Actor {
    login: String,
    #[serde(default)]
    name: Option<String>,
    avatar_url: Option<String>,
}

impl Actor {
    pub fn person(self, talk: Talk<'_>) -> Person {
        let picture = self.avatar_url;
        Person {
            login: self.login,
            name: self.name.filter(|name| !name.trim().is_empty()),
            picture: picture.and_then(|address| talk.pictures.recognize(talk.site, &address)),
        }
    }
}

pub async fn read_viewer(talk: Talk<'_>) -> Result<Person, HostingError> {
    #[derive(Deserialize)]
    struct Data {
        viewer: Actor,
    }
    let query = include_str!("viewer.graphql");
    let Data { viewer } = talk.ask(query, json!({})).await?;
    Ok(viewer.person(talk))
}
