//! `change_request.fetch`: scarica i commit di una richiesta, se qui non ci sono, per vedere che cosa cambia.
//!
//! Non tocca nessun branch: per provarla c'è `change_request.check_out`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{CommitId, OperationError, ProjectPlace, RepositoryId, Risk};

use crate::operation::Operation;
use crate::requests::fetch_request;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequestFetchInput {
    pub repository: RepositoryId,
    pub place: ProjectPlace,
    /// Come li dice `change_request.read`.
    pub base: CommitId,
    pub head: CommitId,
}

/// Ciò che porta una richiesta: i cambiamenti di `commit` rispetto a `since`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FetchedRequest {
    pub commit: CommitId,
    pub since: CommitId,
}

impl Operation for ChangeRequestFetchInput {
    const NAME: &'static str = "change_request.fetch";
    const RISK: Risk = Risk::Remote;

    type Output = FetchedRequest;

    async fn run(self, state: &AppState) -> Result<FetchedRequest, OperationError> {
        let commits = (self.base, self.head);
        let fetching = fetch_request(state, &self.repository, &self.place, commits, Self::NAME);
        Ok(FetchedRequest {
            since: fetching.await?,
            commit: self.head,
        })
    }
}
