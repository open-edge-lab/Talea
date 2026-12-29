//! Ciò che GitHub fa in REST.

use serde_json::{Value, json};

use super::writing::{No, Proposed};
use super::{Reply, Site, TestOpinion};
use crate::http::Request;

impl Site {
    /// Niente se l'indirizzo non è di qui.
    pub(super) fn write_as_github(&mut self, request: &Request, login: &str) -> Option<Reply> {
        let path = request.path.strip_prefix("/api/v3/repos/")?;
        let parts: Vec<_> = path.split('/').collect();
        let [owner, name, "pulls", rest @ ..] = parts.as_slice() else {
            return None;
        };
        let project = format!("{owner}/{name}");
        let content: Value = serde_json::from_slice(&request.body).ok()?;
        let done = match rest {
            [] => self
                .create_pull_request(&project, login, &content)
                .map(|number| (201, json!({ "number": number }))),
            [number, action] => {
                let request = (project.as_str(), number.parse().ok()?);
                self.change_pull_request(request, action, login, &content)
                    .map(|()| (200, json!({})))
            }
            _ => return None,
        };
        Some(match done {
            Ok((code, content)) => Reply::json(code, &content),
            Err(No { code: 422, reason }) => {
                let content =
                    json!({ "message": "Validation Failed", "errors": [{ "message": reason }] });
                Reply::json(422, &content)
            }
            Err(No { code, reason }) => Reply::json(code, &json!({ "message": reason })),
        })
    }

    fn create_pull_request(
        &mut self,
        target: &str,
        login: &str,
        content: &Value,
    ) -> Result<u32, No> {
        let text = |name: &str| content[name].as_str().unwrap_or_default();
        let (source, branch) = match text("head").split_once(':') {
            Some((owner, branch)) => {
                let name = match text("head_repo") {
                    "" => target.split('/').next_back().unwrap_or_default(),
                    name => name,
                };
                (format!("{owner}/{name}"), branch)
            }
            None => (target.to_owned(), text("head")),
        };
        let proposed = Proposed {
            source: &source,
            target,
            branch,
            into: text("base"),
        };
        let is_draft = content["draft"] == true;
        self.open_request(login, &proposed, (text("title"), text("body"), is_draft))
    }

    fn change_pull_request(
        &mut self,
        (project, number): (&str, u32),
        action: &str,
        login: &str,
        content: &Value,
    ) -> Result<(), No> {
        match action {
            "requested_reviewers" => {
                let people = content["reviewers"].as_array().into_iter().flatten();
                let people = people.filter_map(Value::as_str).map(str::to_owned);
                self.ask_reviewers((project, number), &people.collect::<Vec<_>>())
            }
            "reviews" => {
                let opinion = match content["event"].as_str() {
                    Some("APPROVE") => TestOpinion::Approved,
                    Some("REQUEST_CHANGES") => TestOpinion::ChangesRequested,
                    _ => TestOpinion::Commented,
                };
                let text = content["body"].as_str().unwrap_or_default();
                if text.is_empty() && opinion != TestOpinion::Approved {
                    return Err(No::because(422, "body can't be blank"));
                }
                self.review_request((project, number), (login, opinion, text))
            }
            "merge" if !self.people.can_write(login) => {
                Err(No::because(403, "Must have push access to repository"))
            }
            "merge" => {
                let is_squashed = content["merge_method"] != "merge";
                self.merge_request_of((project, number), &content["sha"], is_squashed)
            }
            _ => Err(No::because(404, "Not Found")),
        }
    }
}
