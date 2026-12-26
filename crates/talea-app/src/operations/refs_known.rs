//! `refs.known`: riferimenti su cui è costruita la storia in memoria.
//!
//! All'apertura si leggono comunque per la storia: chiederli con `refs.list` avvierebbe `git` una
//! seconda volta, e più processi insieme si rallentano a vicenda.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, References, RepositoryId, Risk};

use super::refs_list::without_foreign_work_trees;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefsKnownInput {
    pub repository: RepositoryId,
}

impl Operation for RefsKnownInput {
    const NAME: &'static str = "refs.known";
    const RISK: Risk = Risk::Read;

    type Output = References;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let source = state.history_source(&repository).await?;
        let references = repository.history().known_references(&source).await?;
        Ok(without_foreign_work_trees(&references, state))
    }
}
