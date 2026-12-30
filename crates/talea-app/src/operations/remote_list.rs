//! `remote.list`: gli altri posti in cui si trova un repository.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{LeftOutName, OperationError, Remote, RepositoryId, Risk};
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
    /// Nome di quello a cui invia, se non è lo stesso.
    pub sending: Option<String>,
    /// I branch e i tag che non si scaricano. Si sanno dopo essersi collegati.
    pub left_out: Vec<LeftOutName>,
}

impl Operation for RemoteListInput {
    const NAME: &'static str = "remote.list";
    const RISK: Risk = Risk::Read;

    type Output = KnownRemotes;

    async fn run(self, state: &AppState) -> Result<KnownRemotes, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let reading = read_remotes(state.git().await?, repository.layout());
        let known = repository.queue().run(Self::RISK, reading).await?;
        let names = repository.network().remote_names();
        let mut left_out = names.left_out(repository.layout());
        // Quelli di un remoto tolto si ricordano ancora, se si torna indietro.
        left_out.retain(|it| known.all.iter().any(|remote| remote.name == it.remote));
        let current = known.current().map(|remote| remote.name.clone());
        let sending = known.for_sending().map(|remote| remote.name.clone());
        Ok(KnownRemotes {
            sending: sending.filter(|sending| current.as_ref() != Some(sending)),
            current,
            left_out,
            remotes: known.all,
        })
    }
}
