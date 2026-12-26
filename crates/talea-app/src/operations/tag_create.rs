//! `tag.create`: crea un tag su un commit.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{CommitId, CommitMessage, OperationError, ReferenceName, RepositoryId, Risk};

use crate::changes::create_new_tag;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagCreateInput {
    pub repository: RepositoryId,
    pub name: ReferenceName,
    pub commit: CommitId,
    /// Con un messaggio git ricorda anche chi lo ha creato, e quando.
    pub message: Option<CommitMessage>,
}

impl Operation for TagCreateInput {
    const NAME: &'static str = "tag.create";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let turn = state.change(&self.repository).await?;
        create_new_tag(&turn, &self.name, self.commit, self.message.as_ref()).await
    }
}
