//! Le risposte di GitHub.

use serde_json::{Value, json};

use super::graphql::Asked;
use super::people::TestPerson;
use super::{Reply, Site, TestCheck, TestObstacle, TestOpinion, TestRequest};
use crate::http::Request;

impl Site {
    pub(super) fn answer_as_github(&mut self, request: &Request) -> Reply {
        let path = request.path.split('?').next().unwrap_or_default();
        match path {
            "/login/device/code" => return self.offer_code(),
            "/login/oauth/access_token" => return self.give_token(request),
            _ => {}
        }
        let Some(login) = self.caller(request) else {
            return Reply::json(401, &json!({ "message": "Bad credentials" }));
        };
        let Some(asked) = Asked::by(request) else {
            let written = self.write_as_github(request, &login);
            return written.unwrap_or_else(Reply::not_found);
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

    fn github_data(&mut self, asked: &Asked, login: &str) -> Result<Value, String> {
        match asked.name.as_str() {
            "RequestTarget" => {
                let project = asked_project(asked);
                let branches = self.branches_of(&project).into_iter();
                let branches = branches.map(|name| json!({ "name": name }));
                let people = self.people.all().map(actor);
                let permission = if self.people.can_write(login) {
                    "WRITE"
                } else {
                    "READ"
                };
                Ok(json!({
                    "viewer": { "login": login },
                    "repository": self.knows(&project).then(|| json!({
                        "viewerPermission": permission,
                        "defaultBranchRef": { "name": "main" },
                        "refs": { "nodes": branches.collect::<Vec<_>>() },
                        "assignableUsers": { "nodes": people.collect::<Vec<_>>() },
                    })),
                }))
            }
            "Authors" => {
                let commits = self.authors(&asked_project(asked), asked, |author| {
                    json!({ "__typename": "Commit", "author": { "user": author.map(actor) } })
                });
                Ok(json!({ "repository": commits }))
            }
            "RequestId" => {
                let project = asked_project(asked);
                let number = asked.number("number").unwrap_or_default();
                let request = self.request(&project, number);
                let id = request.map(|request| json!({ "id": id_of(request) }));
                Ok(json!({ "repository": { "pullRequest": id } }))
            }
            "MarkReady" => {
                let id = asked.text("request").unwrap_or_default().to_owned();
                let mut requests = self.change_requests.iter_mut();
                let request = requests.find(|request| id_of(request) == id);
                request.ok_or("no such request")?.is_draft = false;
                let changed = json!({ "pullRequest": { "isDraft": false } });
                Ok(json!({ "markPullRequestReadyForReview": changed }))
            }
            "Viewer" => {
                let person = self.people.of(login).ok_or("nobody has this login")?;
                Ok(json!({ "viewer": actor(person) }))
            }
            "Projects" => {
                let projects = self.page_of_projects(asked.text("after"), |project| {
                    json!({
                        "nameWithOwner": project.path,
                        "description": project.description,
                        "isPrivate": project.is_private,
                        "pushedAt": "2026-12-29T11:57:29Z",
                    })
                });
                Ok(json!({ "viewer": { "repositories": projects } }))
            }
            "ChangeRequests" => {
                let project = asked_project(asked);
                let requests = self.requests_of(&project).filter(|request| request.is_open);
                let requests = requests.filter_map(|request| self.pull_request(request));
                let requests: Vec<Value> = requests.collect();
                Ok(json!({
                    "viewer": { "login": login },
                    "repository": self.knows(&project).then(|| json!({
                        "defaultBranchRef": { "name": "main" },
                        "parent": self.parent_of(&project).map(|parent| json!({ "nameWithOwner": parent })),
                        "pullRequests": { "totalCount": requests.len(), "nodes": requests },
                    })),
                }))
            }
            "ChangeRequest" => {
                let project = asked_project(asked);
                let number = asked.number("number").unwrap_or_default();
                let request = self.request(&project, number);
                Ok(json!({
                    "viewer": { "login": login },
                    "repository": self.knows(&project).then(|| json!({
                        "mergeCommitAllowed": true,
                        "squashMergeAllowed": true,
                        "rebaseMergeAllowed": false,
                        "viewerDefaultMergeMethod": "SQUASH",
                        "deleteBranchOnMerge": true,
                        "viewerPermission": if self.people.can_write(login) { "WRITE" } else { "READ" },
                        "pullRequest": request.and_then(|request| self.pull_request(request)),
                    })),
                }))
            }
            other => Err(format!("this server does not know {other}")),
        }
    }
}

impl Site {
    fn actor_of(&self, login: &str) -> Option<Value> {
        self.people.of(login).map(actor)
    }

    /// Niente se non ha più nemmeno un commit.
    fn pull_request(&self, request: &TestRequest) -> Option<Value> {
        let checks = request.checks.iter().map(|(name, check)| {
            let conclusion = match check {
                TestCheck::Running => None,
                TestCheck::Passed => Some("SUCCESS"),
                TestCheck::Failed => Some("TIMED_OUT"),
                TestCheck::Skipped => Some("SKIPPED"),
            };
            json!({
                "__typename": "CheckRun",
                "name": name,
                "status": if conclusion.is_some() { "COMPLETED" } else { "IN_PROGRESS" },
                "conclusion": conclusion,
                "startedAt": "2026-12-29T10:00:00Z",
                "completedAt": conclusion.map(|_| "2026-12-29T10:01:30Z"),
            })
        });
        let has = |wanted| request.checks.iter().any(|(_, check)| *check == wanted);
        let state = match () {
            () if has(TestCheck::Failed) => "FAILURE",
            () if has(TestCheck::Running) => "PENDING",
            () => "SUCCESS",
        };
        let rollup = json!({ "state": state, "contexts": { "nodes": checks.collect::<Vec<_>>() } });
        let rollup = (!request.checks.is_empty()).then_some(rollup);
        let (mergeable, merging, decision) = match request.obstacle {
            _ if request.is_draft => ("MERGEABLE", "DRAFT", None),
            None => ("MERGEABLE", "CLEAN", None),
            Some(TestObstacle::Conflicts) => ("CONFLICTING", "DIRTY", None),
            Some(TestObstacle::ReviewMissing) => ("MERGEABLE", "BLOCKED", Some("REVIEW_REQUIRED")),
            Some(TestObstacle::Outdated) => ("MERGEABLE", "BEHIND", None),
        };
        let asked = request.asked.iter().map(|login| {
            let reviewer = self.actor_of(login).unwrap_or_else(|| {
                // Chi non è iscritto è un gruppo.
                json!({ "__typename": "Team", "name": login })
            });
            json!({ "requestedReviewer": reviewer })
        });
        let reviews = request.reviews.iter().map(|(login, opinion, text)| {
            let state = match opinion {
                TestOpinion::Approved => "APPROVED",
                TestOpinion::ChangesRequested => "CHANGES_REQUESTED",
                TestOpinion::Commented => "COMMENTED",
            };
            json!({ "state": state, "body": text, "author": self.actor_of(login) })
        });
        let source = request.fork.as_ref().unwrap_or(&request.project);
        Some(json!({
            "id": id_of(request),
            "state": if request.is_open { "OPEN" } else { "MERGED" },
            "number": request.number,
            "title": request.title,
            "body": request.body,
            "isDraft": request.is_draft,
            "createdAt": "2026-12-29T09:00:00Z",
            "author": self.actor_of(&request.author),
            "headRefName": request.branch,
            "headRefOid": request.head(&self.git)?,
            "isCrossRepository": request.fork.is_some(),
            "headRepository": self.knows(source).then(|| json!({ "nameWithOwner": source })),
            "baseRefName": request.into,
            "baseRefOid": self.tip(&request.project, &request.into),
            "reviewRequests": { "nodes": asked.collect::<Vec<_>>() },
            "latestReviews": { "nodes": reviews.collect::<Vec<_>>() },
            "commits": { "nodes": [{ "commit": { "statusCheckRollup": rollup } }] },
            "mergeable": mergeable,
            "mergeStateStatus": merging,
            "reviewDecision": decision,
            "comments": { "totalCount": request.comments },
            "reviewThreads": { "totalCount": 0 },
        }))
    }
}

/// Con cui GitHub lo riconosce. Il numero vale solo nel suo progetto.
fn id_of(request: &TestRequest) -> String {
    format!(
        "PR_{}_{}",
        request.project.replace('/', "_"),
        request.number
    )
}

fn asked_project(asked: &Asked) -> String {
    let part = |name| asked.text(name).unwrap_or_default();
    format!("{}/{}", part("owner"), part("name"))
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
