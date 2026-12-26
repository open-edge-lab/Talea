//! `stash.push`: mette da parte tutte le modifiche locali, anche ai file nuovi.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitMessage, OperationError, RepositoryId, Risk};

use crate::changes::stash_everything;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StashPushInput {
    pub repository: RepositoryId,
    /// Per ritrovarle nell'elenco. Se manca, git ne scrive una con il branch e l'ultimo commit.
    pub message: Option<CommitMessage>,
}

impl Operation for StashPushInput {
    const NAME: &'static str = "stash.push";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        let message = self.message.as_ref().map(CommitMessage::as_str);
        stash_everything(&turn, message).await
    }
}
