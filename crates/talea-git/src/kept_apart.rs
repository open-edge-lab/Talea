//! Ciò che si sa dei branch di un remoto sta in `refs/remotes`, e i branch dell'utente altrove. Un repository preparato da
//! altri può però farli coincidere: allora scaricando, inviando o togliendo un remoto cambierebbero quelli dell'utente.

use std::io;
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::Git;
use crate::work_file::is_link;

const PLACE: &str = "refs/remotes/";

/// Da chiamare prima di tutto ciò che può scrivere in `refs/remotes`.
pub async fn check_kept_apart(git: &Git, repository: &RepositoryLayout) -> Result<(), GitError> {
    // Un riferimento può essere solo il nome di un altro, come `origin/HEAD`, e git scriverebbe in quello.
    let reading = git.reading(repository, "for-each-ref", ["--format=%(symref)", PLACE]);
    let names = reading.output().await?;
    let names = String::from_utf8_lossy(&names);
    let mut names = names.lines().filter(|name| !name.is_empty());
    if let Some(name) = names.find(|name| !name.starts_with(PLACE)) {
        let place = name.to_owned();
        return Err(GitError::RemoteBranchesElsewhere { place });
    }
    let folder = repository.common_dir().join(PLACE);
    let link = tokio::task::spawn_blocking(move || find_linked_folder(&folder)).await;
    match link.map_err(io::Error::other).flatten() {
        Ok(None) => Ok(()),
        Ok(Some(link)) => Err(GitError::RemoteBranchesElsewhere {
            place: link.display().to_string(),
        }),
        Err(error) => Err(GitError::file(repository.common_dir(), error)),
    }
}

/// Una cartella che porta altrove, fra questa e quelle che contiene. Un file che è un collegamento git invece lo
/// sostituisce, senza seguirlo.
fn find_linked_folder(folder: &Path) -> io::Result<Option<PathBuf>> {
    if is_link(folder) {
        return Ok(Some(folder.to_owned()));
    }
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        // Un repository senza remoti, o che tiene i riferimenti in un altro modo.
        Err(error) if is_not_a_folder(&error) => return Ok(None),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let path = entry?.path();
        let is_file = path.metadata().is_ok_and(|found| found.is_file());
        if !is_file && let Some(link) = find_linked_folder(&path)? {
            return Ok(Some(link));
        }
    }
    Ok(None)
}

fn is_not_a_folder(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}
