//! Che cosa entra nel prossimo commit.

use talea_core::{ChosenFiles, RepositoryLayout};

use crate::error::GitError;
use crate::runner::ChangingGit;

/// Mette in stage i file così come sono adesso, anche se sono nuovi o eliminati.
pub async fn stage_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let change = git.change(repository, "add", ["--all"]);
    let staged = change.on_files(files.names()).run().await;
    staged.map(drop).map_err(outdated_if_missing)
}

/// Riporta lo stage dei file all'ultimo commit. I file di lavoro non cambiano.
pub async fn unstage_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let change = git.change(repository, "reset", ["--quiet"]);
    change.on_files(files.names()).run().await.map(drop)
}

/// Un file può sparire fra il momento in cui lo si vede e il clic.
fn outdated_if_missing(error: GitError) -> GitError {
    match error {
        GitError::Failed { stderr, .. } if stderr.contains("did not match any file") => {
            GitError::Outdated { reason: stderr }
        }
        error => error,
    }
}
