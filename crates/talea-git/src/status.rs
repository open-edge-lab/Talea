//! Stato della cartella di lavoro.

mod parser;

use std::path::Path;

use talea_core::WorkTreeStatus;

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
    "--ignore-submodules=none",
];

pub async fn read_status(git: &Git, work_tree: &Path) -> Result<WorkTreeStatus, GitError> {
    let output = git.read(work_tree, COMMAND, ARGUMENTS).await?;
    parser::parse(&output).map_err(|reason| GitError::InvalidOutput {
        command: COMMAND,
        reason: reason.to_string(),
    })
}
