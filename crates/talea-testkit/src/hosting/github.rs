//! Le risposte di GitHub.

use serde_json::{Value, json};

use super::graphql::Asked;
use super::people::TestPerson;
use super::{Reply, Site};
use crate::http::Request;

impl Site {
    pub(super) fn answer_as_github(&mut self, request: &Request) -> Reply {
        let path = request.path.split('?').next().unwrap_or_default();
        match path {
            "/login/device/code" => return self.offer_code(),
            "/login/oauth/access_token" => return self.give_token(request),
            _ => {}
        }
        let Some(asked) = Asked::by(request) else {
            return Reply::not_found();
        };
        let Some(login) = self.caller(request) else {
            return Reply::json(401, &json!({ "message": "Bad credentials" }));
        };
        let answered = self
            .github_data(&asked, &login)
            .and_then(|data| asked.select(&data));
        match answered {
            Ok(data) => Reply::json(200, &json!({ "data": data })),
            Err(message) => Reply::json(
                200,
                &json!({ "errors": [{ "message": message }], "data": null }),
            ),
        }
    }

    fn github_data(&self, asked: &Asked, login: &str) -> Result<Value, String> {
        match asked.name.as_str() {
            "Viewer" => {
                let person = self.people.of(login).ok_or("nobody has this login")?;
                Ok(json!({ "viewer": actor(person) }))
            }
            other => Err(format!("this server does not know {other}")),
        }
    }
}

fn actor(person: &TestPerson) -> Value {
    json!({
        "__typename": "User",
        "login": person.login,
        "name": person.name,
        // GitHub ne dà sempre una: per chi non l'ha scelta la disegna.
        "avatarUrl": person.picture,
    })
}
