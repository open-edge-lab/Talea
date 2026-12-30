//! Il primo commit creato dopo un altro.

use std::collections::BTreeSet;

use talea_core::{CommitDetails, CommitId, RepositoryLayout, Signature};

use crate::comparison::compare;
use crate::error::GitError;
use crate::runner::Git;

/// Il primo dei commit creati da `before` in poi, di cui l'ultimo è `after`. Niente se non ce ne sono.
pub async fn read_first_created(
    git: &Git,
    repository: &RepositoryLayout,
    before: CommitId,
    after: CommitId,
) -> Result<Option<CommitId>, GitError> {
    let created = format!("{before}..{after}");
    let arguments = ["--first-parent", "--reverse", created.as_str(), "--"];
    let output = git
        .reading(repository, "rev-list", arguments)
        .output()
        .await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.lines().next().and_then(CommitId::parse))
}

/// File cambiati fra due commit.
pub async fn read_changed_names(
    git: &Git,
    repository: &RepositoryLayout,
    before: CommitId,
    after: CommitId,
) -> Result<BTreeSet<String>, GitError> {
    let change = compare(git, repository, &before.to_string(), &after.to_string()).await?;
    Ok(change.into_all_names())
}

/// Vero se fra i commit creati da `before` ad `after` ce n'è uno con autore, data e titolo di questo.
pub async fn has_copy_of(
    git: &Git,
    repository: &RepositoryLayout,
    (before, after): (CommitId, CommitId),
    original: &CommitDetails,
) -> Result<bool, GitError> {
    let created = format!("{before}..{after}");
    let format = "--format=%at%x00%ae%x00%an%x00%s";
    let arguments = ["--no-commit-header", format, created.as_str(), "--"];
    let reading = git.reading(repository, "rev-list", arguments);
    let output = String::from_utf8_lossy(&reading.output().await?).into_owned();
    let Signature { name, email, at } = &original.author;
    let known = format!("{at}\0{email}\0{name}\0{}", original.subject);
    Ok(output.lines().any(|line| line == known))
}
