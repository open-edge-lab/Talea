//! `push.overwrite`: mette un branch al posto di quello del remoto, e i commit che c'erano solo lì spariscono per
//! tutti.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, OperationError, ReferenceName, RemotePlace, RepositoryId, Risk};

use crate::operation::Operation;
use crate::pushing::{PushOutcome, Sending, overwrite};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushOverwriteInput {
    pub repository: RepositoryId,
    /// Branch locale.
    pub branch: ReferenceName,
    pub remote: String,
    /// Nome del branch nel remoto.
    pub name: ReferenceName,
    /// Commit a cui si trovava quando l'utente ha deciso. Se nel frattempo è cambiato, non si sovrascrive nulla.
    pub seen: CommitId,
}

impl Operation for PushOverwriteInput {
    const NAME: &'static str = "push.overwrite";
    const RISK: Risk = Risk::Destructive;

    type Output = PushOutcome;

    async fn run(self, state: &AppState) -> Result<PushOutcome, OperationError> {
        let Self {
            repository,
            branch,
            remote,
            name,
            seen,
        } = self;
        let sending = Sending {
            branch: branch.to_string(),
            to: RemotePlace { remote, name },
        };
        overwrite(state, &repository, sending, seen, Self::NAME).await
    }
}
