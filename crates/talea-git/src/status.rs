//! Stato della cartella di lavoro.

mod parser;

use talea_core::{RepositoryLayout, WorkTreeStatus};

use crate::error::GitError;
use crate::runner::Git;

const COMMAND: &str = "status";

/// Opzioni sempre esplicite, così il risultato non dipende dalla configurazione dell'utente.
const ARGUMENTS: &[&str] = &[
    "--porcelain=v2",
    "-z",
    "--branch",
    "--show-stash",
    "--ahead-behind",
    "--untracked-files=all",
    "--find-renames",
    // Confronta solo il commit registrato: entrare in un submodule eseguirebbe git con la
    // configurazione di quest'ultimo.
    "--ignore-submodules=dirty",
];

pub async fn read_status(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<WorkTreeStatus, GitError> {
    if let RepositoryLayout::Bare { git_dir } = repository {
        return Err(GitError::WithoutWorkTree {
            directory: git_dir.clone(),
        });
    }
    let output = git.read_content(repository, COMMAND, ARGUMENTS).await?;
    parser::parse(&output).map_err(|reason| GitError::InvalidOutput {
        command: COMMAND,
        reason: reason.to_string(),
    })
}
