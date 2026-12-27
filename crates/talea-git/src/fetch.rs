//! Scaricare ciò che c'è di nuovo in un remoto.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::network_failure::network_failure;
use crate::runner::{ChangingGit, Network};

const COMMAND: &str = "fetch";

/// Scarica i commit nuovi di un remoto e aggiorna ciò che si sa dei suoi branch. I branch dell'utente e i suoi file
/// non cambiano. `remote` è fra quelli di [`crate::read_remotes`].
pub async fn fetch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    network: &Network,
) -> Result<(), GitError> {
    let run = async |prune: Option<&str>| {
        let fixed = [
            "--progress",
            // Chi lavora anche dal terminale può averci lasciato qualcosa da unire.
            "--no-write-fetch-head",
        ];
        let named = ["--end-of-options", remote];
        let arguments = fixed.into_iter().chain(prune).chain(named);
        let change = git.change(repository, COMMAND, arguments);
        change.over(network).answer().await
    };
    let mut answer = run(None).await?;
    if answer.exit_code != Some(0) && answer.stderr.contains("git remote prune") {
        // Al posto del branch `a`, che un collega ha eliminato, ora c'è `a/b`: finché si ricorda il primo non c'è posto
        // per il secondo.
        answer = run(Some("--prune")).await?;
    }
    if answer.exit_code == Some(0) {
        Ok(())
    } else {
        Err(network_failure(answer, COMMAND))
    }
}
