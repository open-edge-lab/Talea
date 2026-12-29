//! Una merge request, per com'è in un elenco.

use serde::Deserialize;
use talea_core::{
    ChangeRequestSummary, ChecksState, CommitId, HostingService, Opinion, ProjectPath,
    ReferenceName, RequestSource, Review, Reviewer,
};

use super::pipeline::Pipeline;
use crate::gitlab::User;
use crate::moment::seconds;
use crate::page::Page;
use crate::talk::Talk;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeRequest {
    /// Il numero nel progetto, scritto come testo.
    iid: String,
    title: String,
    draft: bool,
    created_at: String,
    pub author: Option<User>,
    source_branch: String,
    target_branch: String,
    /// Manca finché GitLab non ha preparato la richiesta.
    diff_head_sha: Option<String>,
    source_project: Option<Placed>,
    reviewers: Option<Page<Asked>>,
    pub head_pipeline: Option<Pipeline>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    full_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    #[serde(flatten)]
    user: User,
    merge_request_interaction: Option<Interaction>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Interaction {
    review_state: Option<ReviewState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewState {
    Approved,
    RequestedChanges,
    Reviewed,
    /// Non l'ha ancora guardata, o ha appena cominciato.
    #[serde(other)]
    Awaited,
}

impl Placed {
    pub fn project(&self) -> Option<ProjectPath> {
        ProjectPath::parse(HostingService::GitLab, &self.full_path)
    }
}

impl MergeRequest {
    /// Niente se un branch o un commit hanno un nome che git non accetterebbe.
    pub fn summary(
        self,
        talk: Talk<'_>,
        project: &ProjectPath,
        viewer: Option<&str>,
    ) -> Option<ChangeRequestSummary> {
        let is_waiting_for_me = self.reviews(talk, viewer).any(|review| {
            // Chi ha già risposto non deve rifarlo.
            review.is_own && review.opinion == Opinion::Awaited
        });
        let source = match &self.source_project {
            Some(source) if project.is_same_as(&source.full_path) => RequestSource::SameProject,
            source => match source.as_ref().and_then(Placed::project) {
                Some(project) => RequestSource::Fork { project },
                None => RequestSource::Unknown,
            },
        };
        let checks = self.head_pipeline.as_ref();
        Some(ChangeRequestSummary {
            number: self.iid.parse().ok()?,
            title: without_draft(&self.title, self.draft).to_owned(),
            created_at: seconds(&self.created_at),
            branch: ReferenceName::parse(self.source_branch)?,
            source,
            into: ReferenceName::parse(self.target_branch)?,
            head: CommitId::parse(&self.diff_head_sha?)?,
            is_draft: self.draft,
            checks: checks.map_or(ChecksState::None, |pipeline| pipeline.status.of_all()),
            is_waiting_for_me,
            author: self.author.map(|author| author.person(talk)),
        })
    }

    pub fn reviews(&self, talk: Talk<'_>, viewer: Option<&str>) -> impl Iterator<Item = Review> {
        let asked = self.reviewers.iter().flat_map(Page::items);
        asked.map(move |asked| {
            let state = asked.merge_request_interaction.as_ref();
            let state = state.and_then(|interaction| interaction.review_state);
            Review {
                is_own: viewer == Some(&asked.user.username),
                reviewer: Reviewer::Person {
                    person: asked.user.clone().person(talk),
                },
                opinion: match state {
                    Some(ReviewState::Approved) => Opinion::Approved,
                    Some(ReviewState::RequestedChanges) => Opinion::ChangesRequested,
                    Some(ReviewState::Reviewed) => Opinion::Commented,
                    Some(ReviewState::Awaited) | None => Opinion::Awaited,
                },
                text: String::new(),
            }
        })
    }
}

/// GitLab scrive nel titolo che è una bozza: qui si vede già in un altro modo.
fn without_draft(title: &str, is_draft: bool) -> &str {
    let known = ["Draft:", "[Draft]", "(Draft)"];
    let rest = known.iter().find_map(|mark| title.strip_prefix(mark));
    rest.filter(|_| is_draft).map_or(title, str::trim_start)
}

#[cfg(test)]
mod tests {
    use super::without_draft;

    #[test]
    fn the_title_of_a_draft_does_not_say_it_twice() {
        assert_eq!(without_draft("Draft: fix it", true), "fix it");
        assert_eq!(without_draft("[Draft] fix it", true), "fix it");
        assert_eq!(
            without_draft("Drafts are listed", true),
            "Drafts are listed"
        );
        assert_eq!(without_draft("Draft: fix it", false), "Draft: fix it");
    }
}
