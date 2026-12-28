//! `push.read_overwritten`: che cosa sparirebbe dal remoto, mettendo il branch corrente al posto del suo.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::pushing::{OverwriteForecast, read_overwritten};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushReadOverwrittenInput {
    pub repository: RepositoryId,
}

impl Operation for PushReadOverwrittenInput {
    const NAME: &'static str = "push.read_overwritten";
    const RISK: Risk = Risk::Read;

    type Output = OverwriteForecast;

    async fn run(self, state: &AppState) -> Result<OverwriteForecast, OperationError> {
        read_overwritten(state, &self.repository).await
    }
}
