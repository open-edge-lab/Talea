//! Scaricare ciò che c'è di nuovo in un remoto.

use talea_core::{CommitId, ReferenceName, RepositoryLayout};

use crate::error::GitError;
use crate::named_references::NamedReference;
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
    fetch_with(git, repository, remote, None, network).await
}

/// Come [`fetch`], la prima volta: anche i tag che non portano a nessun branch.
pub async fn fetch_everything(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    network: &Network,
) -> Result<(), GitError> {
    fetch_with(git, repository, remote, Some("--tags"), network).await
}

async fn fetch_with(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    tags: Option<&str>,
    network: &Network,
) -> Result<(), GitError> {
    let run = async |prune: Option<&str>| {
        let fixed = [
            "--progress",
            // Chi lavora anche dal terminale può averci lasciato qualcosa da unire.
            "--no-write-fetch-head",
        ];
        let named = ["--end-of-options", remote];
        let arguments = fixed.into_iter().chain(tags).chain(prune).chain(named);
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

/// Scarica un solo branch, e dice a che commit si trova adesso. Niente se nel remoto non c'è più.
pub async fn fetch_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    name: &ReferenceName,
    network: &Network,
) -> Result<Option<CommitId>, GitError> {
    let known = format!("refs/remotes/{remote}/{name}");
    let names = format!("+refs/heads/{name}:{known}");
    let arguments = [
        "--progress",
        "--no-write-fetch-head",
        "--end-of-options",
        remote,
        &names,
    ];
    let change = git.change(repository, COMMAND, arguments);
    let answer = change.over(network).answer().await?;
    if answer.stderr.contains("couldn't find remote ref") {
        return Ok(None);
    }
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    let known = NamedReference::read(git.reader(), repository, known).await?;
    Ok(known.commit())
}

/// Vero se nel remoto c'è un branch, o un tag, con quel nome completo.
pub async fn is_in_remote(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    name: &str,
    network: &Network,
) -> Result<bool, GitError> {
    const COMMAND: &str = "ls-remote";
    let change = git.change(repository, COMMAND, ["--end-of-options", remote, name]);
    let answer = change.over(network).answer().await?;
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    // Cerca anche i nomi che finiscono così.
    let output = String::from_utf8_lossy(&answer.stdout);
    let mut names = output.lines().filter_map(|line| line.split_once('\t'));
    Ok(names.any(|(_, found)| found == name))
}
