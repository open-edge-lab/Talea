//! Le risposte di GitLab.

use serde_json::{Value, json};

use super::graphql::Asked;
use super::people::TestPerson;
use super::{Reply, Site};
use crate::http::Request;

impl Site {
    pub(super) fn answer_as_gitlab(&mut self, request: &Request) -> Reply {
        let path = request.path.split('?').next().unwrap_or_default();
        match path {
            "/oauth/authorize_device" => return self.offer_code(),
            "/oauth/token" => return self.give_token(request),
            _ => {}
        }
        let caller = self.caller(request);
        let Some(login) = caller else {
            return Reply::json(401, &json!({ "message": "401 Unauthorized" }));
        };
        let Some(asked) = Asked::by(request) else {
            return Reply::not_found();
        };
        let answered = self
            .gitlab_data(&asked, &login)
            .and_then(|data| asked.select(&data));
        match answered {
            Ok(data) => Reply::json(200, &json!({ "data": data })),
            Err(message) => Reply::json(200, &json!({ "errors": [{ "message": message }] })),
        }
    }

    fn gitlab_data(&self, asked: &Asked, login: &str) -> Result<Value, String> {
        match asked.name.as_str() {
            "Viewer" => {
                let person = self.people.of(login).ok_or("nobody has this login")?;
                Ok(json!({ "currentUser": user(person) }))
            }
            other => Err(format!("this server does not know {other}")),
        }
    }
}

fn user(person: &TestPerson) -> Value {
    json!({
        "username": person.login,
        "name": person.name,
        "avatarUrl": person.picture,
    })
}
