//! Una merge request, con tutto ciò che se ne sa.

use serde::Deserialize;
use talea_core::{
    ChangeRequest, Check, CommitId, MergeObstacle, MergeWay, Opinion, ProjectPath, RequestState,
    Review, Reviewer,
};

use super::pipeline::Job;
use super::request::MergeRequest;
use crate::gitlab::User;
use crate::page::Page;
use crate::talk::Talk;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    #[serde(flatten)]
    summary: MergeRequest,
    state: State,
    /// Manca finché GitLab non ha preparato la richiesta.
    diff_refs: Option<DiffRefs>,
    description: Option<String>,
    detailed_merge_status: Option<String>,
    user_notes_count: Option<u32>,
    squash_on_merge: bool,
    squash_read_only: bool,
    should_remove_source_branch: Option<bool>,
    force_remove_source_branch: Option<bool>,
    user_permissions: Permissions,
    approved_by: Option<Page<User>>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Opened,
    Merged,
    Closed,
    /// Bloccata per un attimo, mentre si unisce.
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DiffRefs {
    start_sha: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Permissions {
    can_merge: bool,
}

impl Details {
    pub fn request(
        self,
        talk: Talk<'_>,
        project: &ProjectPath,
        viewer: Option<&str>,
    ) -> Option<ChangeRequest> {
        let jobs = self.summary.head_pipeline.as_ref();
        let jobs = jobs.and_then(|pipeline| pipeline.jobs.as_ref());
        let checks = jobs.into_iter().flat_map(Page::items);
        let checks: Vec<Check> = checks.filter_map(Job::check).collect();
        let mut reviews: Vec<Review> = self.summary.reviews(talk, viewer).collect();
        // Può approvarla anche chi non era fra i revisori.
        let approvals = self.approved_by.into_iter().flat_map(Page::into_items);
        for approver in approvals {
            let is_own = viewer == Some(&approver.username);
            let reviewer = Reviewer::Person {
                person: approver.person(talk),
            };
            if reviews.iter().all(|review| review.reviewer != reviewer) {
                reviews.push(Review {
                    reviewer,
                    opinion: Opinion::Approved,
                    text: String::new(),
                    is_own,
                });
            }
        }
        let author = self.summary.author.as_ref();
        let is_own = author.is_some_and(|author| viewer == Some(&author.username));
        let deletes_branch = self
            .should_remove_source_branch
            .or(self.force_remove_source_branch)
            .unwrap_or_default();
        let merge_ways = match (self.squash_on_merge, self.squash_read_only) {
            _ if !self.user_permissions.can_merge => Vec::new(),
            (true, true) => vec![MergeWay::Squash],
            (false, true) => vec![MergeWay::Usual],
            (true, false) => vec![MergeWay::Squash, MergeWay::Usual],
            (false, false) => vec![MergeWay::Usual, MergeWay::Squash],
        };
        Some(ChangeRequest {
            summary: self.summary.summary(talk, project, viewer)?,
            state: match self.state {
                State::Merged => RequestState::Merged,
                State::Closed => RequestState::Closed,
                State::Opened | State::Other => RequestState::Open,
            },
            base: CommitId::parse(&self.diff_refs?.start_sha)?,
            body: self.description.unwrap_or_default(),
            is_own,
            checks,
            reviews,
            comments: self.user_notes_count.unwrap_or_default(),
            merge_ways,
            obstacle: obstacle(self.detailed_merge_status.as_deref()),
            deletes_branch,
        })
    }
}

fn obstacle(status: Option<&str>) -> Option<MergeObstacle> {
    Some(match status {
        Some("MERGEABLE") => return None,
        Some("DRAFT_STATUS") => MergeObstacle::Draft,
        Some("CONFLICT") => MergeObstacle::Conflicts,
        Some("CI_MUST_PASS") => MergeObstacle::ChecksFailed,
        Some("CI_STILL_RUNNING") => MergeObstacle::ChecksRunning,
        Some("NOT_APPROVED") => MergeObstacle::ReviewMissing,
        Some("REQUESTED_CHANGES") => MergeObstacle::ChangesRequested,
        Some("DISCUSSIONS_NOT_RESOLVED") => MergeObstacle::DiscussionsOpen,
        Some("NEED_REBASE") => MergeObstacle::Outdated,
        Some("UNCHECKED" | "CHECKING" | "PREPARING" | "APPROVALS_SYNCING") | None => {
            MergeObstacle::Undecided
        }
        Some(_) => MergeObstacle::OtherRule,
    })
}
