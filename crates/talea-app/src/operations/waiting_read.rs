//! `waiting.read`: modifiche locali che Talea aveva messo da parte e non ha ancora potuto rimettere a posto.
//!
//! Succede se Talea si è chiusa a metà, o se l'operazione che aspettavano è stata conclusa da un altro
//! programma.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{CommitId, OperationError, RepositoryId, Risk};

use crate::changes::read_left_behind;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitingReadInput {
    pub repository: RepositoryId,
}

/// Modifiche rimaste indietro.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LeftBehind {
    /// Stash che le contiene: si riprendono con `stash.pop`.
    pub stash: CommitId,
}

impl Operation for WaitingReadInput {
    const NAME: &'static str = "waiting.read";
    const RISK: Risk = Risk::Read;

    type Output = Option<LeftBehind>;

    async fn run(self, state: &AppState) -> Result<Option<LeftBehind>, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let read = read_left_behind(state.git().await?, repository.layout());
        let stash = repository.queue().run(Self::RISK, read).await?;
        Ok(stash.map(|stash| LeftBehind { stash }))
    }
}
