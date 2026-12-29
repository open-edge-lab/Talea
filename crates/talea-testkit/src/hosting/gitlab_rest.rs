//! Ciò che GitLab fa in REST.

use serde_json::{Value, json};

use super::writing::{No, Proposed};
use super::{Reply, Site, TestOpinion};
use crate::http::Request;

impl Site {
    /// Niente se l'indirizzo non è di qui.
    pub(super) fn write_as_gitlab(&mut self, request: &Request, login: &str) -> Option<Reply> {
        let path = request.path.strip_prefix("/api/v4/projects/")?;
        let parts: Vec<_> = path.split('/').collect();
        let [project, "merge_requests", rest @ ..] = parts.as_slice() else {
            return None;
        };
        let project = project.replace("%2F", "/");
        let content: Value = serde_json::from_slice(&request.body).ok()?;
        let done = match rest {
            [] => self
                .create_merge_request(&project, login, &content)
                .map(|number| (201, json!({ "iid": number }))),
            [number, action] => {
                let request = (project.as_str(), number.parse().ok()?);
                self.change_merge_request(request, action, login, &content)
                    .map(|()| (200, json!({ "state": "merged" })))
            }
            _ => return None,
        };
        Some(match done {
            Ok((code, content)) => Reply::json(code, &content),
            Err(No { code, reason }) => {
                // GitLab dà un motivo per volta, ma dentro un elenco.
                let code = if code == 422 { 409 } else { code };
                Reply::json(code, &json!({ "message": [reason] }))
            }
        })
    }

    fn create_merge_request(
        &mut self,
        source: &str,
        login: &str,
        content: &Value,
    ) -> Result<u32, No> {
        let text = |name: &str| content[name].as_str().unwrap_or_default();
        // Un progetto si riconosce dal suo posto nell'elenco.
        let target = content["target_project_id"].as_u64();
        let target = match target {
            Some(id) => {
                let known = usize::try_from(id)
                    .ok()
                    .and_then(|id| self.projects.get(id));
                known.map(|project| project.path.clone())
            }
            None => Some(source.to_owned()),
        };
        let target = target.ok_or_else(|| No::because(404, "404 Project Not Found"))?;
        let proposed = Proposed {
            source,
            target: &target,
            branch: text("source_branch"),
            into: text("target_branch"),
        };
        let title = text("title");
        let draft = title.strip_prefix("Draft: ");
        let written = (draft.unwrap_or(title), text("description"), draft.is_some());
        self.open_request(login, &proposed, written)
    }

    fn change_merge_request(
        &mut self,
        (project, number): (&str, u32),
        action: &str,
        login: &str,
        content: &Value,
    ) -> Result<(), No> {
        if !self.people.can_write(login) && action != "notes" {
            // Lo stesso codice di un token scaduto.
            return Err(No::because(401, "401 Unauthorized"));
        }
        match action {
            "approve" => {
                if !self.is_current(project, number, &content["sha"]) {
                    return Err(No::because(409, "SHA does not match HEAD of source branch"));
                }
                let review = (login, TestOpinion::Approved, "");
                self.review_request((project, number), review)
            }
            "notes" => {
                let text = content["body"].as_str().unwrap_or_default().to_owned();
                let request = self.request_mut(project, number)?;
                request.comments += 1;
                request.notes.push((login.to_owned(), text));
                Ok(())
            }
            "merge" => {
                let removes = &content["should_remove_source_branch"];
                assert_eq!(removes, false, "the branch is deleted by Talea");
                let is_squashed = content["squash"] == true;
                self.merge_request_of((project, number), &content["sha"], is_squashed)
            }
            _ => Err(No::because(404, "404 Not Found")),
        }
    }
}
