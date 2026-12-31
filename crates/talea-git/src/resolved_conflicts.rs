//! Conflitti già risolti dell'operazione in corso.

use talea_core::{RepositoryLayout, Resolution, ResolvedConflict};

use crate::chosen_versions::ChosenVersions;
use crate::error::GitError;
use crate::runner::Git;
use crate::staged_file::{Entry, OURS, SETTLED, THEIRS, read_entries};

/// Conflitti già risolti dell'operazione in corso, e come.
pub async fn read_resolved(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ResolvedConflict>, GitError> {
    let conflicts = read_entries(git, repository, "--resolve-undo", &[]).await?;
    if conflicts.is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<_> = conflicts.keys().map(String::as_str).collect();
    let mut staged = read_entries(git, repository, "--stage", &names).await?;
    let known = ChosenVersions::read(repository);
    let resolved = conflicts.into_iter().filter_map(|(path, conflict)| {
        let entries = staged.remove(&path).unwrap_or_default();
        let is_open = entries.iter().any(|entry| entry.version != SETTLED);
        (!is_open).then(|| {
            let result = entries.first();
            let known = known.resolution_of(&path, &conflict, result);
            let resolution = known.unwrap_or_else(|| resolution(&conflict, result));
            ResolvedConflict { resolution, path }
        })
    });
    Ok(resolved.collect())
}

fn resolution(conflict: &[Entry], chosen: Option<&Entry>) -> Resolution {
    let is_version = |version: u8| {
        let known = conflict.iter().find(|entry| entry.version == version);
        match (known, chosen) {
            (Some(known), Some(chosen)) => {
                known.object == chosen.object && known.mode == chosen.mode
            }
            (known, chosen) => known.is_none() && chosen.is_none(),
        }
    };
    if is_version(OURS) {
        Resolution::Ours
    } else if is_version(THEIRS) {
        Resolution::Theirs
    } else {
        Resolution::Edited
    }
}
