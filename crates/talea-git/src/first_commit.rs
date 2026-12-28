//! Il primo commit creato dopo un altro.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

use crate::comparison::compare;
use crate::error::GitError;
use crate::runner::Git;

/// File cambiati fra `before` e il primo dei commit creati da lì in poi, di cui l'ultimo è `after`. Niente se non ce ne
/// sono.
pub async fn read_first_change(
    git: &Git,
    repository: &RepositoryLayout,
    before: CommitId,
    after: CommitId,
) -> Result<Option<BTreeSet<String>>, GitError> {
    let created = format!("{before}..{after}");
    let arguments = ["--first-parent", "--reverse", created.as_str(), "--"];
    let output = git
        .reading(repository, "rev-list", arguments)
        .output()
        .await?;
    let output = String::from_utf8_lossy(&output);
    let Some(first) = output.lines().next() else {
        return Ok(None);
    };
    let change = compare(git, repository, &before.to_string(), first).await?;
    Ok(Some(change.into_all_names()))
}
