//! `worktree.add`: apre un branch in un'altra cartella, collegata allo stesso repository.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ReferenceName, RepositoryId, Risk};
use talea_git::Destination;

use crate::changes::add_linked_folder;
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorktreeAddInput {
    pub repository: RepositoryId,
    /// Percorso completo della cartella da creare. Quella che la contiene deve esistere.
    pub folder: PathBuf,
    pub branch: WorktreeBranch,
}

/// Branch da aprire nella nuova cartella.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorktreeBranch {
    Local {
        name: ReferenceName,
    },
    /// Branch di un remoto: ne nasce uno locale che lo segue.
    Remote {
        remote: ReferenceName,
        name: ReferenceName,
    },
}

impl Operation for WorktreeAddInput {
    const NAME: &'static str = "worktree.add";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let folder = state.folder_access().resolve_new(self.folder).await?;
        let turn = state.change(&self.repository).await?;
        match &self.branch {
            WorktreeBranch::Local { name } => {
                add_linked_folder(&turn, &folder, Destination::Branch(name)).await
            }
            WorktreeBranch::Remote { remote, name } => {
                let upstream = format!("refs/remotes/{remote}/{name}");
                let upstream = &upstream;
                add_linked_folder(&turn, &folder, Destination::Tracking { name, upstream }).await
            }
        }
    }
}
