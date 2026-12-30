//! `worktree.add`: apre un branch in un'altra cartella, collegata allo stesso repository.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{AnyBranch, OperationError, RepositoryId, Risk};
use talea_git::Destination;

use crate::changes::{add_linked_folder, find_followed};
use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorktreeAddInput {
    pub repository: RepositoryId,
    /// Percorso completo della cartella da creare. Quella che la contiene deve esistere.
    pub folder: PathBuf,
    /// Branch da aprire. Da quello di un remoto ne nasce uno locale che lo segue.
    pub branch: AnyBranch,
}

impl Operation for WorktreeAddInput {
    const NAME: &'static str = "worktree.add";
    const RISK: Risk = Risk::LocalWrite;

    type Output = ();

    async fn run(self, state: &AppState) -> Result<(), OperationError> {
        let folder = state.folder_access().resolve_new(self.folder).await?;
        let turn = state.change(&self.repository).await?;
        let upstream;
        let destination = match &self.branch {
            AnyBranch::Local { name } => Destination::Branch(name),
            AnyBranch::Remote { name, .. } => {
                upstream = find_followed(&turn, &self.branch).await?.full_name();
                Destination::Tracking {
                    name,
                    upstream: &upstream,
                }
            }
        };
        add_linked_folder(&turn, &folder, destination).await
    }
}
