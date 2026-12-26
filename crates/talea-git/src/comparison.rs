//! Nomi dei file diversi fra due commit.

use std::collections::BTreeSet;

use talea_core::RepositoryLayout;

use crate::commit::COMPARE;
use crate::error::GitError;
use crate::runner::Git;

/// Modo con cui un commit registra un submodule, che è già una cartella a sé.
const SUBMODULE: &str = "160000";

/// Differenze fra due commit, divise per ciò che comportano sul disco.
#[derive(Debug, Default)]
pub(crate) struct Comparison {
    pub added: BTreeSet<String>,
    pub changed: BTreeSet<String>,
    pub removed: BTreeSet<String>,
}

pub(crate) async fn compare(
    git: &Git,
    repository: &RepositoryLayout,
    from: &str,
    to: &str,
) -> Result<Comparison, GitError> {
    let arguments = ["-r", "--raw", "-z", "--no-renames", from, to, "--"];
    let output = git.reading(repository, COMPARE, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let mut fields = output.split_terminator('\0');
    let mut comparison = Comparison::default();
    // Per ogni file `:<modo> <modo> <prima> <dopo> <stato>`, poi il nome.
    while let (Some(description), Some(name)) = (fields.next(), fields.next()) {
        let is_submodule = description.split(' ').nth(1) == Some(SUBMODULE);
        let name = name.to_owned();
        match description.chars().next_back() {
            Some('D') => comparison.removed.insert(name),
            _ if is_submodule => false,
            Some('A') => comparison.added.insert(name),
            _ => comparison.changed.insert(name),
        };
    }
    Ok(comparison)
}
