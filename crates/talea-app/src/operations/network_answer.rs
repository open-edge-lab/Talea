//! `network.answer`: risponde a ciò che git, o ssh, ha chiesto per collegarsi a un server.
//!
//! Come `repo.trust`, la decisione è dell'utente: non va mai offerta a un LLM (decisione 0006).

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, QuestionAnswer, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkAnswerInput {
    /// Se manca, è quello che si sta clonando.
    pub repository: Option<RepositoryId>,
    /// Quella che l'utente ha visto.
    pub question: u64,
    pub answer: QuestionAnswer,
}

impl Operation for NetworkAnswerInput {
    const NAME: &'static str = "network.answer";
    const RISK: Risk = Risk::Destructive;

    /// Falso se la domanda non c'è più.
    type Output = bool;

    async fn run(self, state: &AppState) -> Result<bool, OperationError> {
        let network = state.transferring(self.repository.as_ref()).await?;
        let (question, answer) = (self.question, self.answer);
        Ok(network.is_some_and(|network| network.answer(question, answer)))
    }
}
