//! `network.answer`: risponde a ciò che git, o ssh, ha chiesto per collegarsi a un server.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, QuestionAnswer, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkAnswerInput {
    pub repository: RepositoryId,
    /// Quella che l'utente ha visto.
    pub question: u64,
    pub answer: QuestionAnswer,
}

impl Operation for NetworkAnswerInput {
    const NAME: &'static str = "network.answer";
    const RISK: Risk = Risk::LocalWrite;

    /// Falso se la domanda non c'è più.
    type Output = bool;

    async fn run(self, state: &AppState) -> Result<bool, OperationError> {
        let repository = state.repository(&self.repository).await?;
        Ok(repository.network().answer(self.question, self.answer))
    }
}
