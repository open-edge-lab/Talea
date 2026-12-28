//! Riconosce i commit dell'utente che qui sono stati riscritti dopo averli inviati.

use talea_core::{CommitId, MissingCommits, RepositoryLayout};

use crate::error::GitError;
use crate::identity::read_identity;
use crate::runner::Git;

/// Spostamenti del branch fra cui cercare.
const MOST_MOVEMENTS: &str = "--max-count=200";

/// Vero se nel remoto, a `commit`, ci sono solo versioni precedenti di ciò che ha scritto l'utente: il branch le ha già
/// contenute, e i commit che ora gli mancano sono tutti suoi. Quelli di un altro non si danno mai per superati.
pub async fn is_own_rewrite(
    git: &Git,
    repository: &RepositoryLayout,
    branch: &str,
    commit: CommitId,
    missing: &MissingCommits,
) -> Result<bool, GitError> {
    let is_all_known = missing.total == u64::try_from(missing.commits.len()).unwrap_or(u64::MAX);
    if !is_all_known || !has_contained(git, repository, branch, commit).await? {
        return Ok(false);
    }
    if missing.commits.is_empty() {
        // Dopo un rebase le modifiche sono tutte qui, in altri commit.
        return Ok(true);
    }
    let Some(own) = read_identity(git, repository).await?.email else {
        return Ok(false);
    };
    let commits = missing.commits.iter().map(|known| known.commit.to_string());
    let options = ["--no-walk", "--no-show-signature", "--format=%ae%n%ce"];
    let options = options.into_iter().map(str::to_owned);
    let arguments = options.chain(commits).chain(["--".to_owned()]);
    let output = git.reading(repository, "log", arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.lines().all(|email| email == own))
}

/// Vero se il branch si è già trovato in un punto che conteneva quel commit.
async fn has_contained(
    git: &Git,
    repository: &RepositoryLayout,
    branch: &str,
    commit: CommitId,
) -> Result<bool, GitError> {
    let branch = format!("refs/heads/{branch}");
    let options = ["--walk-reflogs", "--no-show-signature", MOST_MOVEMENTS];
    let arguments = options.into_iter().chain(["--format=%H", &branch, "--"]);
    let output = git.reading(repository, "log", arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let places = output.lines().map(str::to_owned);
    // Ciò che resta di `commit` togliendo tutto quello a cui il branch è già arrivato.
    let options = ["--max-count=1", "--ignore-missing"].map(str::to_owned);
    let arguments = options
        .into_iter()
        .chain([commit.to_string(), "--not".to_owned()])
        .chain(places)
        .chain(["--".to_owned()]);
    let reading = git.reading(repository, "rev-list", arguments);
    let left = reading.output().await?;
    Ok(!output.is_empty() && left.is_empty())
}
