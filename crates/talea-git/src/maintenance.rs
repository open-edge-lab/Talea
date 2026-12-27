//! Riordino dei dati di un repository.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::ChangingGit;

/// Riordina i dati di git, se ne hanno accumulati abbastanza. Dal terminale lo fa ogni fetch, prima di finire: può durare
/// minuti, quindi Talea lo impedisce ai propri comandi e lo chiede a parte.
pub async fn tidy_up(git: &ChangingGit, repository: &RepositoryLayout) -> Result<(), GitError> {
    let change = git.change(repository, "maintenance", ["run", "--auto", "--quiet"]);
    change.run().await.map(drop)
}
