//! Che cosa scrivere in una richiesta nuova. Titolo e testo vengono dai commit: quasi sempre bastano così.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{
    CommitId, ErrorCode, MissingCommits, OperationError, ProjectPlace, ReferenceName, RepositoryId,
    Risk,
};
use talea_git::{NamedReference, read_added_since, read_commit};

use super::HostedProjects;
use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Proposal {
    pub title: String,
    pub body: String,
    /// Quanti commit porta. Manca se qui non si conosce il branch in cui va unita.
    pub commits: Option<u64>,
}

pub async fn propose(
    state: &AppState,
    id: &RepositoryId,
    place: &ProjectPlace,
    (branch, into): (&ReferenceName, &ReferenceName),
) -> Result<Proposal, OperationError> {
    let site = state.accounts().site(&place.server).await?;
    let projects = HostedProjects::read(state, id).await?;
    let base = projects.known_tip(&projects.at(site.service, place), into);
    let repository = state.repository(id).await?;
    let (git, layout) = (state.git().await?, repository.layout());
    let reading = async {
        let found = NamedReference::read(git, layout, NamedReference::branch(branch)).await?;
        let tip = found.commit().ok_or_else(|| {
            let detail = format!("the branch {branch} does not exist any more");
            OperationError::new(ErrorCode::FilesChanged, detail)
        })?;
        let added = match base {
            Some(base) => Some(read_added_since(git, layout, base, tip).await?),
            None => None,
        };
        let last = read_commit(git, layout, tip).await?;
        Ok::<_, OperationError>((tip, added, last))
    };
    let (tip, added, last) = repository.queue().run(Risk::Read, reading).await?;
    let body = match &added {
        Some(added) if !is_only(added, tip) => list_of(added),
        _ => last.body,
    };
    Ok(Proposal {
        title: last.subject,
        body,
        commits: added.map(|added| added.total),
    })
}

fn is_only(added: &MissingCommits, tip: CommitId) -> bool {
    added.total == 1 && added.commits.first().is_some_and(|it| it.commit == tip)
}

/// Un commit per riga, nell'ordine in cui sono stati fatti.
fn list_of(added: &MissingCommits) -> String {
    let subjects = added.commits.iter().rev();
    let lines: Vec<_> = subjects.map(|it| format!("- {}", it.subject)).collect();
    lines.join("\n")
}
