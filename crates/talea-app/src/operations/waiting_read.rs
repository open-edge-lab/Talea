//! `waiting.read`: modifiche locali che Talea ha messo da parte, e che non sono ancora tornate al loro posto.
//!
//! Di solito aspettano la fine di un'operazione in pausa. Restano indietro se Talea si è chiusa a metà, o se
//! quell'operazione è stata conclusa da un altro programma.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::changes::{WaitingStashes, read_waiting_stashes};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitingReadInput {
    pub repository: RepositoryId,
}

impl Operation for WaitingReadInput {
    const NAME: &'static str = "waiting.read";
    const RISK: Risk = Risk::Read;

    type Output = WaitingStashes;

    async fn run(self, state: &AppState) -> Result<WaitingStashes, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let read = read_waiting_stashes(state.git().await?, repository.layout());
        Ok(repository.queue().run(Self::RISK, read).await?)
    }
}
