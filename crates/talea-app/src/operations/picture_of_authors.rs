//! `picture.of_authors`: le immagini di chi ha scritto dei commit, per ciò che ne sa GitHub o GitLab.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, CommitPicture, OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::requests::HostedProjects;
use crate::state::AppState;

/// Di più non se ne vedono insieme.
const MOST_COMMITS: usize = 120;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PictureOfAuthorsInput {
    pub repository: RepositoryId,
    /// Ne basta uno per autore. Contano i primi 120.
    pub commits: Vec<CommitId>,
}

impl Operation for PictureOfAuthorsInput {
    const NAME: &'static str = "picture.of_authors";
    const RISK: Risk = Risk::Read;

    /// Niente se per il repository non c'è un account collegato. Mancano i commit che il servizio non conosce.
    type Output = Option<Vec<CommitPicture>>;

    async fn run(mut self, state: &AppState) -> Result<Self::Output, OperationError> {
        self.commits.truncate(MOST_COMMITS);
        let projects = HostedProjects::read(state, &self.repository).await?;
        let Some(hosted) = projects.known.first() else {
            return Ok(None);
        };
        let authors = state.accounts().authors(hosted, &self.commits).await?;
        Ok(Some(authors))
    }
}
