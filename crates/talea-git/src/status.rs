//! Stato della cartella di lavoro.

mod parser;

use talea_core::{RepositoryLayout, WorkTreeStatus};

use crate::error::GitError;
use crate::paused::read_paused;
use crate::resolved_conflicts::read_resolved;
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
    let reading = git.reading(repository, COMMAND, ARGUMENTS);
    let output = reading.of_work_files().output().await?;
    let mut status = parser::parse(&output).map_err(|reason| GitError::InvalidOutput {
        command: COMMAND,
        reason: reason.to_string(),
    })?;
    status.paused = read_paused(git, repository).await?;
    if status.paused.is_some() || !status.conflicted.is_empty() {
        status.resolved = read_resolved(git, repository).await?;
    }
    Ok(status)
}
