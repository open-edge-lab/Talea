//! Unione di due versioni di un file, senza passare dalla cartella né dallo stage.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::hashing::store_content;
use crate::object_id::ObjectId;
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
    let Versions { base, ours, theirs } = versions;
    // Collegamenti e submodule non hanno righe.
    let is_file = |version: &Registered| version.mode.starts_with("100");
    if ![base, ours, theirs].into_iter().all(is_file) {
        return Ok(None);
    }
    let objects = [ours, base, theirs].map(|version| Some(version.object));
    let answer = merge_file(git, repository, objects).await?;
    // Risponde con quanti sono i conflitti, o con un errore se non è testo.
    let Some(merged) = answer.filter(|answer| answer.is_whole) else {
        return Ok(None);
    };
    let is_mode_theirs = theirs.mode != base.mode;
    let mode = if is_mode_theirs { theirs } else { ours }.mode.clone();
    let object = store_content(git, repository, merged.content).await?;
    Ok(Some(Registered { mode, object }))
}

/// Due versioni di un file insieme.
pub struct MergedFile {
    /// Dove si scontrano contiene i segni che le separano.
    pub content: Vec<u8>,
    /// Vero se non si scontrano da nessuna parte.
    pub is_whole: bool,
}

/// La versione corrente, quella da cui vengono tutte e due, e quella in arrivo. Senza quella di partenza sono state
/// aggiunte tutte e due. Niente se non sono file di testo.
pub async fn merge_file(
    git: &Git,
    repository: &RepositoryLayout,
    versions: [Option<ObjectId>; 3],
) -> Result<Option<MergedFile>, GitError> {
    /// Oltre questo numero non sono conflitti.
    const MOST_CONFLICTS: i32 = 127;
    let folder =
        tempfile::tempdir().map_err(|error| GitError::file(&std::env::temp_dir(), error))?;
    let places = ["ours", "base", "theirs"].map(|name| folder.path().join(name));
    for (place, object) in places.iter().zip(versions) {
        let content = match object {
            Some(object) => {
                let arguments = ["blob".to_owned(), object.to_string()];
                let reading = git.reading(repository, "cat-file", arguments);
                reading.of_real_objects().output().await?
            }
            None => Vec::new(),
        };
        std::fs::write(place, content).map_err(|error| GitError::file(place, error))?;
    }
    let options = ["--stdout", "--quiet"].map(Into::into);
    let arguments = options
        .into_iter()
        .chain(places.map(std::path::PathBuf::into_os_string));
    let reading = git.reading(repository, "merge-file", arguments);
    let (code, content) = reading.answer().await?;
    Ok(match code {
        Some(count @ 0..=MOST_CONFLICTS) => Some(MergedFile {
            content,
            is_whole: count == 0,
        }),
        _ => None,
    })
}
