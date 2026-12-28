//! Ciò che si sa dei branch di un remoto sta in `refs/remotes`, e i branch dell'utente altrove. Un repository preparato da
//! altri può però farli coincidere, in un verso o nell'altro: allora scaricando, inviando o togliendo un remoto
//! cambierebbero quelli dell'utente.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::Git;

const PLACE: &str = "refs/remotes/";

/// Da chiamare prima di tutto ciò che può scrivere in `refs/remotes`.
pub async fn check_kept_apart(git: &Git, repository: &RepositoryLayout) -> Result<(), GitError> {
    let elsewhere = |place: &str| GitError::RemoteBranchesElsewhere {
        place: place.to_owned(),
    };
    // Un riferimento può essere solo il nome di un altro, come `origin/HEAD`, e git scriverebbe in quello.
    let format = "--format=%(refname) %(symref)";
    let reading = git.reading(repository, "for-each-ref", [format]);
    let names = reading.output().await?;
    let names = String::from_utf8_lossy(&names);
    let head = read_head_name(&repository.git_dir().join("HEAD"));
    let head = head.as_deref().map(|name| ("HEAD", name));
    let pairs = names.lines().filter_map(|line| line.split_once(' '));
    let mut others = pairs.filter(|(_, other)| !other.is_empty()).chain(head);
    let is_remote = |name: &str| name.starts_with(PLACE);
    if let Some((name, other)) = others.find(|(name, other)| is_remote(name) != is_remote(other)) {
        return Err(elsewhere(if is_remote(name) { other } else { name }));
    }
    let folder = repository.common_dir().join("refs");
    let link = tokio::task::spawn_blocking(move || find_linked_folder(&folder)).await;
    match link.map_err(io::Error::other).flatten() {
        Ok(None) => Ok(()),
        Ok(Some(link)) => Err(elsewhere(&link.to_string_lossy())),
        Err(error) => Err(GitError::file(repository.common_dir(), error)),
    }
}

/// Il riferimento di cui `HEAD` è solo un altro nome. Può essere anche un collegamento, come nei repository più vecchi.
fn read_head_name(head: &Path) -> Option<String> {
    const LONGEST: u64 = 4096;
    if let Ok(target) = std::fs::read_link(head) {
        return Some(target.to_string_lossy().replace('\\', "/"));
    }
    let mut content = Vec::new();
    let file = std::fs::File::open(head).ok()?;
    file.take(LONGEST).read_to_end(&mut content).ok()?;
    let content = String::from_utf8_lossy(&content);
    let name = content.strip_prefix("ref:")?;
    Some(name.trim().to_owned())
}

/// Una cartella che porta altrove, fra quelle che questa contiene. Un file che è un collegamento git invece lo
/// sostituisce, senza seguirlo.
fn find_linked_folder(folder: &Path) -> io::Result<Option<PathBuf>> {
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            // Un repository che tiene i riferimenti in un altro modo, o una cartella che git ha appena tolto.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let (path, kind) = (entry.path(), entry.file_type()?);
            if kind.is_symlink() && !path.is_file() {
                return Ok(Some(path));
            }
            if kind.is_dir() {
                folders.push(path);
            }
        }
    }
    Ok(None)
}
