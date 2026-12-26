//! `history.published`: quanti commit del branch corrente, dopo quello indicato, sono già in un remoto.
//!
//! Serve prima di riscriverli: chi li ha già scaricati si ritroverebbe con due versioni.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{AnyBranch, CommitId, OperationError, RepositoryId, Risk};
use talea_git::count_published;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryPublishedInput {
    pub repository: RepositoryId,
    /// Commit da cui non si toccherebbe più nulla, o branch su cui si sposterebbero gli altri.
    pub since: Since,
}

/// Da dove cominciare a contare.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Since {
    Commit { commit: CommitId },
    Branch { branch: AnyBranch },
}

impl Operation for HistoryPublishedInput {
    const NAME: &'static str = "history.published";
    const RISK: Risk = Risk::Read;

    type Output = u64;

    async fn run(self, state: &AppState) -> Result<u64, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let since = match self.since {
            Since::Commit { commit } => commit.to_string(),
            Since::Branch { branch } => branch.full_name(),
        };
        let git = state.git().await?;
        Ok(count_published(git, repository.layout(), &since).await?)
    }
}
