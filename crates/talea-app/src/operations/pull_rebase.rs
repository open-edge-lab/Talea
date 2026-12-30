//! `pull.rebase`: riceve i commit nuovi, e ci riapplica sopra quelli dell'utente.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, PullWay, RepositoryId, Risk};

use crate::changes::{PullOutcome, WantedPull};
use crate::operation::Operation;
use crate::pulling::pull;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PullRebaseInput {
    pub repository: RepositoryId,
    /// L'ultimo dei commit che l'utente ha visto non esserci più nel remoto, e che non vuole tenere: è `last` in
    /// [`PullOutcome::Rewritten`]. Senza, se Talea non è sicura che siano stati tolti lo chiede.
    pub withdrawn: Option<CommitId>,
}

impl Operation for PullRebaseInput {
    const NAME: &'static str = "pull.rebase";
    const RISK: Risk = Risk::Remote;

    type Output = PullOutcome;

    async fn run(self, state: &AppState) -> Result<PullOutcome, OperationError> {
        let wanted = WantedPull {
            way: Some(PullWay::Rebase),
            withdrawn: self.withdrawn,
        };
        pull(state, &self.repository, wanted, Self::NAME).await
    }
}
