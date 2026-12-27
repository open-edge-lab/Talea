//! `remote.fetch`: scarica ciò che c'è di nuovo in un remoto, senza toccare né branch né file.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{OperationError, RepositoryId, Risk};

use crate::network::{ChosenRemote, NetworkTask};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RemoteFetchInput {
    pub repository: RepositoryId,
    /// Se manca è quello con cui lavora il branch corrente.
    pub remote: Option<String>,
    /// Vero se non l'ha chiesto l'utente: allora non fa domande, e solo dove lui ha già usato il remoto.
    pub is_automatic: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FetchOutcome {
    Done,
    /// Un controllo automatico che non era il caso di fare.
    Skipped,
}

impl Operation for RemoteFetchInput {
    const NAME: &'static str = "remote.fetch";
    const RISK: Risk = Risk::Remote;

    type Output = FetchOutcome;

    async fn run(self, state: &AppState) -> Result<FetchOutcome, OperationError> {
        let remote = self.remote.as_deref();
        let remote = ChosenRemote::find(state, &self.repository, remote).await?;
        if self.is_automatic && !remote.can_be_checked(state).await? {
            return Ok(FetchOutcome::Skipped);
        }
        let task = NetworkTask {
            operation: Self::NAME,
            remote: remote.name().to_owned(),
            is_automatic: self.is_automatic,
        };
        let Some(turn) = state.connect(&self.repository, task).await? else {
            return Ok(FetchOutcome::Skipped);
        };
        if !self.is_automatic {
            remote.remember(state).await;
        }
        turn.fetch(remote.name()).await?;
        Ok(FetchOutcome::Done)
    }
}
