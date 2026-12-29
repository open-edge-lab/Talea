//! Le risposte di GitLab.

use serde_json::{Value, json};

use super::graphql::Asked;
use super::people::TestPerson;
use super::writing::No;
use super::{Reply, Site, TestCheck, TestObstacle, TestOpinion, TestRequest};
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
            let written = self.write_as_gitlab(request, &login);
            return written.unwrap_or_else(Reply::not_found);
        };
        let answered = self
            .gitlab_data(&asked, &login)
            .and_then(|data| asked.select(&data));
        match answered {
            Ok(data) => Reply::json(200, &json!({ "data": data })),
            Err(message) => Reply::json(200, &json!({ "errors": [{ "message": message }] })),
        }
    }

    fn gitlab_data(&mut self, asked: &Asked, login: &str) -> Result<Value, String> {
        let project = asked.text("project").unwrap_or_default();
        let number = asked.number("number").unwrap_or_default();
        // Di una modifica che non riesce GitLab dice perché nella risposta.
        let changed = |name: &str, done: Result<(), No>| {
            let errors: Vec<_> = done.err().into_iter().map(|no| no.reason).collect();
            Ok(json!({ name: { "errors": errors } }))
        };
        match asked.name.as_str() {
            "RequestTarget" => {
                let people = self
                    .people
                    .all()
                    .map(|person| json!({ "user": user(person) }));
                Ok(json!({
                    "currentUser": { "username": login },
                    "project": self.knows(project).then(|| json!({
                        "repository": {
                            "rootRef": "main",
                            "branchNames": self.branches_of(project),
                        },
                        "projectMembers": { "nodes": people.collect::<Vec<_>>() },
                    })),
                }))
            }
            "ProjectId" => {
                let place = self.projects.iter().position(|known| known.path == project);
                let id =
                    place.map(|place| json!({ "id": format!("gid://gitlab/Project/{place}") }));
                Ok(json!({ "project": id }))
            }
            "SetReviewers" => {
                let people = asked.texts("people");
                let done = self.ask_reviewers((project, number), &people);
                changed("mergeRequestSetReviewers", done)
            }
            "RequestChanges" => {
                let request = self.request(project, number);
                let is_reviewer = request.is_some_and(|request| request.is_reviewed_by(login));
                let done = if is_reviewer {
                    let review = (login, TestOpinion::ChangesRequested, "");
                    self.review_request((project, number), review)
                } else {
                    Err(No::because(422, "Reviewer not found"))
                };
                changed("mergeRequestRequestChanges", done)
            }
            "MarkReady" => {
                let request = self.request_mut(project, number);
                let done = request.map(|request| request.is_draft = false);
                changed("mergeRequestSetDraft", done)
            }
            "Viewer" => {
                let person = self.people.of(login).ok_or("nobody has this login")?;
                Ok(json!({ "currentUser": user(person) }))
            }
            "Projects" => {
                let projects = self.page_of_projects(asked.text("after"), |project| {
                    let visibility = if project.is_private {
                        "private"
                    } else {
                        "public"
                    };
                    json!({
                        "fullPath": project.path,
                        "description": project.description,
                        "visibility": visibility,
                        "lastActivityAt": "2026-12-29T12:57:29.123+01:00",
                    })
                });
                Ok(json!({ "projects": projects }))
            }
            "ChangeRequests" => {
                let project = asked.text("project").unwrap_or_default();
                let requests = self.requests_of(project).filter(|request| request.is_open);
                let requests = requests.filter_map(|request| self.merge_request(request, login));
                let requests: Vec<Value> = requests.collect();
                Ok(json!({
                    "currentUser": { "username": login },
                    "project": self.knows(project).then(|| json!({
                        "repository": { "rootRef": "main" },
                        "forkedFrom": self.parent_of(project).map(|parent| json!({ "fullPath": parent })),
                        "mergeRequests": { "count": requests.len(), "nodes": requests },
                    })),
                }))
            }
            "ChangeRequest" => {
                let project = asked.text("project").unwrap_or_default();
                let number = asked.number("number").unwrap_or_default();
                let request = self.request(project, number);
                Ok(json!({
                    "currentUser": { "username": login },
                    "project": self.knows(project).then(|| json!({
                        "mergeRequest": request.and_then(|request| self.merge_request(request, login)),
                    })),
                }))
            }
            other => Err(format!("this server does not know {other}")),
        }
    }
}

impl Site {
    /// Niente se non ha più nemmeno un commit.
    fn merge_request(&self, request: &TestRequest, login: &str) -> Option<Value> {
        let jobs = request.checks.iter().map(|(name, check)| {
            let status = match check {
                TestCheck::Running => "RUNNING",
                TestCheck::Passed => "SUCCESS",
                TestCheck::Failed => "FAILED",
                TestCheck::Skipped => "SKIPPED",
            };
            json!({ "name": name, "status": status, "duration": 90, "allowFailure": false })
        });
        let has = |wanted| request.checks.iter().any(|(_, check)| *check == wanted);
        let state = match () {
            () if has(TestCheck::Failed) => "FAILED",
            () if has(TestCheck::Running) => "PENDING",
            () => "SUCCESS",
        };
        let pipeline = json!({ "status": state, "jobs": { "nodes": jobs.collect::<Vec<_>>() } });
        let person = |login: &str| self.people.of(login).map(user);
        let reviewer = |login: &str, state: &str| {
            let mut reviewer = person(login)?;
            reviewer["mergeRequestInteraction"] = json!({ "reviewState": state });
            Some(reviewer)
        };
        let asked = request.asked.iter();
        let asked = asked.filter_map(|login| reviewer(login, "UNREVIEWED"));
        let given = request.reviews.iter().filter_map(|(login, opinion, _)| {
            let state = match opinion {
                TestOpinion::Approved => "APPROVED",
                TestOpinion::ChangesRequested => "REQUESTED_CHANGES",
                TestOpinion::Commented => "REVIEWED",
            };
            reviewer(login, state)
        });
        let approved = request.reviews.iter();
        let approved = approved.filter(|(_, opinion, _)| *opinion == TestOpinion::Approved);
        let approved = approved.filter_map(|(login, ..)| person(login));
        let status = match request.obstacle {
            _ if request.is_draft => "DRAFT_STATUS",
            None => "MERGEABLE",
            Some(TestObstacle::Conflicts) => "CONFLICT",
            Some(TestObstacle::ReviewMissing) => "NOT_APPROVED",
            Some(TestObstacle::Outdated) => "NEED_REBASE",
        };
        let title = if request.is_draft {
            format!("Draft: {}", request.title)
        } else {
            request.title.clone()
        };
        let source = request.fork.as_ref().unwrap_or(&request.project);
        Some(json!({
            "iid": request.number.to_string(),
            "state": if request.is_open { "opened" } else { "merged" },
            "title": title,
            "description": request.body,
            "draft": request.is_draft,
            "createdAt": "2026-12-29T09:00:00Z",
            "author": person(&request.author),
            "sourceBranch": request.branch,
            "targetBranch": request.into,
            "diffHeadSha": request.head(&self.git)?,
            "diffRefs": { "startSha": self.tip(&request.project, &request.into) },
            "sourceProject": self.knows(source).then(|| json!({ "fullPath": source })),
            "reviewers": { "nodes": asked.chain(given).collect::<Vec<_>>() },
            "approvedBy": { "nodes": approved.collect::<Vec<_>>() },
            "headPipeline": (!request.checks.is_empty()).then_some(pipeline),
            "detailedMergeStatus": status,
            "userNotesCount": request.comments,
            "squashOnMerge": true,
            "squashReadOnly": false,
            "shouldRemoveSourceBranch": null,
            "forceRemoveSourceBranch": true,
            "userPermissions": { "canMerge": self.people.can_write(login) },
        }))
    }
}

fn user(person: &TestPerson) -> Value {
    json!({
        "username": person.login,
        "name": person.name,
        "avatarUrl": person.picture,
    })
}
