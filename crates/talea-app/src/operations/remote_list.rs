//! `remote.list`: gli altri posti in cui si trova un repository.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{OperationError, Remote, RepositoryId, Risk};
use talea_git::read_remotes;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoteListInput {
    pub repository: RepositoryId,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KnownRemotes {
    pub remotes: Vec<Remote>,
    /// Nome di quello con cui lavora il branch corrente. Manca se non si capisce quale sia.
    pub current: Option<String>,
}

impl Operation for RemoteListInput {
    const NAME: &'static str = "remote.list";
    const RISK: Risk = Risk::Read;

    type Output = KnownRemotes;

    async fn run(self, state: &AppState) -> Result<KnownRemotes, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let reading = read_remotes(state.git().await?, repository.layout());
        let known = repository.queue().run(Self::RISK, reading).await?;
        Ok(KnownRemotes {
            current: known.current().map(|remote| remote.name.clone()),
            remotes: known.all,
        })
    }
}
