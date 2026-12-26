//! `refs.list`: rilegge branch, tag, modifiche messe da parte e cartelle di lavoro.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, References, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefsListInput {
    pub repository: RepositoryId,
}

impl Operation for RefsListInput {
    const NAME: &'static str = "refs.list";
    const RISK: Risk = Risk::Read;

    type Output = References;

    async fn run(self, state: &AppState) -> Result<Self::Output, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let source = state.history_source(&repository).await?;
        // Riferimenti nuovi possono portare a commit nuovi: la storia li segue da sola.
        let references = repository.history().refresh(source).await?;
        Ok(without_foreign_work_trees(&references, state))
    }
}

/// Le altre cartelle di lavoro possono stare fuori da quelle permesse al servizio web, che allora non ne
/// deve rivelare l'esistenza.
pub(super) fn without_foreign_work_trees(references: &References, state: &AppState) -> References {
    let mut references = references.clone();
    let work_trees = &mut references.work_trees;
    work_trees.retain(|work_tree| state.folder_access().allows(&work_tree.path));
    if let [_only] = work_trees.as_slice() {
        work_trees.clear();
    }
    references
}
