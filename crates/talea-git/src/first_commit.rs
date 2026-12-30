//! Il primo commit creato dopo un altro.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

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
