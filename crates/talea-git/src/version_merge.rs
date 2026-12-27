//! Unione di due versioni di un file, senza passare dalla cartella né dallo stage.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::hashing::store_content;
use crate::registered::Registered;
use crate::runner::Git;

/// Le versioni da unire, e quella da cui vengono tutte e due.
#[derive(Debug, Clone, Copy)]
pub struct Versions<'a> {
    pub base: &'a Registered,
    pub ours: &'a Registered,
    pub theirs: &'a Registered,
}

/// Niente se hanno cambiato le stesse righe, o se non sono file di testo.
pub async fn merge_versions(
    git: &Git,
    repository: &RepositoryLayout,
    versions: Versions<'_>,
) -> Result<Option<Registered>, GitError> {
    const COMMAND: &str = "merge-file";
    let Versions { base, ours, theirs } = versions;
    // Collegamenti e submodule non hanno righe.
    let is_file = |version: &Registered| version.mode.starts_with("100");
    if ![base, ours, theirs].into_iter().all(is_file) {
        return Ok(None);
    }
    let folder =
        tempfile::tempdir().map_err(|error| GitError::file(&std::env::temp_dir(), error))?;
    let places = ["ours", "base", "theirs"].map(|name| folder.path().join(name));
    for (place, version) in places.iter().zip([ours, base, theirs]) {
        let arguments = ["blob".to_owned(), version.object.to_string()];
        let reading = git.reading(repository, "cat-file", arguments);
        let content = reading.of_real_objects().output().await?;
        std::fs::write(place, content).map_err(|error| GitError::file(place, error))?;
    }
    let options = ["--stdout", "--quiet"].map(Into::into);
    let arguments = options
        .into_iter()
        .chain(places.map(std::path::PathBuf::into_os_string));
    let merged = git.reading(repository, COMMAND, arguments).output().await;
    let merged = match merged {
        Ok(merged) => merged,
        // Risponde con quanti sono i conflitti, o con un errore se non è testo.
        Err(GitError::Failed { .. }) => return Ok(None),
        Err(error) => return Err(error),
    };
    let is_mode_theirs = theirs.mode != base.mode;
    let mode = if is_mode_theirs { theirs } else { ours }.mode.clone();
    let object = store_content(git, repository, merged).await?;
    Ok(Some(Registered { mode, object }))
}
