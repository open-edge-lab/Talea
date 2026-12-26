//! `tag.delete`: elimina un tag locale.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::delete_known_tag;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagDeleteInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
}

impl Operation for TagDeleteInput {
    const NAME: &'static str = "tag.delete";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        delete_known_tag(&turn, &self.name).await
    }
}
