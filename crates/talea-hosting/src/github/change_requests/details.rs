//! Una pull request, con tutto ciò che se ne sa.

use serde::Deserialize;
use talea_core::{
    ChangeRequest, ChangeRequestSummary, Check, ChecksState, CommitId, MergeObstacle, MergeWay,
    Opinion, ProjectPath, RequestState, Review, Reviewer,
};

use super::checks::Context;
use super::request::PullRequest;
use crate::github::Actor;
use crate::page::{Count, Page};
use crate::talk::Talk;

/// I dettagli, insieme a ciò che il progetto permette.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    #[serde(flatten)]
    allowed: Ways,
    viewer_default_merge_method: Method,
    delete_branch_on_merge: bool,
    /// Manca se chi guarda non ne ha nessuno.
    viewer_permission: Option<String>,
    pub pull_request: Option<Details>,
}

/// Modi di unire che il progetto ammette.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ways {
    merge_commit_allowed: bool,
    squash_merge_allowed: bool,
    rebase_merge_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Method {
    Merge,
    Squash,
    Rebase,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    #[serde(flatten)]
    summary: PullRequest,
    state: State,
    base_ref_oid: String,
    body: String,
    mergeable: String,
    merge_state_status: String,
    review_decision: Option<String>,
    comments: Count,
    review_threads: Count,
    latest_reviews: Option<Page<Given>>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum State {
    Open,
    Merged,
    Closed,
}

#[derive(Debug, Deserialize)]
struct Given {
    state: ReviewState,
    body: String,
    author: Option<Actor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum ReviewState {
    Approved,
    ChangesRequested,
    Commented,
    /// Ritirata, o non ancora inviata.
    #[serde(other)]
    Other,
}

impl Details {
    pub fn request(
        self,
        talk: Talk<'_>,
        project: &ProjectPath,
        viewer: &str,
        rules: &Rules,
    ) -> Option<ChangeRequest> {
        let checks = self.summary.rollup().and_then(|it| it.contexts.as_ref());
        let checks: Vec<Check> = checks
            .into_iter()
            .flat_map(Page::items)
            .filter_map(Context::check)
            .collect();
        let awaited = self.summary.asked().filter_map(|asked| {
            Some(Review {
                reviewer: asked.reviewer(talk)?,
                opinion: Opinion::Awaited,
                text: String::new(),
                is_own: asked.login() == Some(viewer),
            })
        });
        let awaited: Vec<Review> = awaited.collect();
        let is_own = self
            .summary
            .author
            .as_ref()
            .is_some_and(|it| it.login == viewer);
        let summary = self.summary.summary(talk, project, viewer)?;
        let given = self.latest_reviews.into_iter().flat_map(Page::into_items);
        let given = given.filter_map(|given| {
            let author = given.author?;
            Some(Review {
                is_own: author.login == viewer,
                reviewer: Reviewer::Person {
                    person: author.person(talk),
                },
                opinion: match given.state {
                    ReviewState::Approved => Opinion::Approved,
                    ReviewState::ChangesRequested => Opinion::ChangesRequested,
                    ReviewState::Commented => Opinion::Commented,
                    ReviewState::Other => return None,
                },
                text: given.body.trim().to_owned(),
            })
        });
        // A chi si è chiesto di nuovo non serve più l'opinione di prima.
        let given = given.filter(|review| awaited.iter().all(|it| it.reviewer != review.reviewer));
        let mut reviews: Vec<Review> = given.collect();
        reviews.extend(awaited);
        let obstacle = obstacle(
            &summary,
            &self.mergeable,
            &self.merge_state_status,
            self.review_decision.as_deref(),
        );
        Some(ChangeRequest {
            summary,
            state: match self.state {
                State::Open => RequestState::Open,
                State::Merged => RequestState::Merged,
                State::Closed => RequestState::Closed,
            },
            base: CommitId::parse(&self.base_ref_oid)?,
            body: self.body,
            is_own,
            checks,
            reviews,
            comments: self.comments.total_count + self.review_threads.total_count,
            merge_ways: rules.merge_ways(),
            obstacle,
            deletes_branch: rules.delete_branch_on_merge,
        })
    }
}

impl Rules {
    /// Per primo quello usato l'ultima volta.
    fn merge_ways(&self) -> Vec<MergeWay> {
        let can_write = ["ADMIN", "MAINTAIN", "WRITE"];
        let permission = self.viewer_permission.as_deref().unwrap_or_default();
        if !can_write.contains(&permission) {
            return Vec::new();
        }
        let allowed = &self.allowed;
        let mut ways = vec![
            (allowed.merge_commit_allowed, Method::Merge, MergeWay::Merge),
            (
                allowed.squash_merge_allowed,
                Method::Squash,
                MergeWay::Squash,
            ),
            (
                allowed.rebase_merge_allowed,
                Method::Rebase,
                MergeWay::Rebase,
            ),
        ];
        ways.retain(|(is_allowed, ..)| *is_allowed);
        ways.sort_by_key(|(_, method, _)| *method != self.viewer_default_merge_method);
        ways.into_iter().map(|(.., way)| way).collect()
    }
}

/// GitHub dice solo che qualcosa la blocca: il motivo si ricava dal resto.
fn obstacle(
    summary: &ChangeRequestSummary,
    mergeable: &str,
    state: &str,
    decision: Option<&str>,
) -> Option<MergeObstacle> {
    let checks = match summary.checks {
        ChecksState::Failed => Some(MergeObstacle::ChecksFailed),
        ChecksState::Running => Some(MergeObstacle::ChecksRunning),
        ChecksState::None | ChecksState::Passed => None,
    };
    if summary.is_draft {
        return Some(MergeObstacle::Draft);
    }
    match (mergeable, state) {
        ("CONFLICTING", _) | (_, "DIRTY") => Some(MergeObstacle::Conflicts),
        ("UNKNOWN", _) | (_, "UNKNOWN") => Some(MergeObstacle::Undecided),
        (_, "BEHIND") => Some(MergeObstacle::Outdated),
        (_, "CLEAN" | "HAS_HOOKS") => None,
        (_, "UNSTABLE") => checks,
        _ => match decision {
            Some("CHANGES_REQUESTED") => Some(MergeObstacle::ChangesRequested),
            Some("REVIEW_REQUIRED") => Some(MergeObstacle::ReviewMissing),
            _ => checks.or(Some(MergeObstacle::OtherRule)),
        },
    }
}
