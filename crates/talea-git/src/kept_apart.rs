//! Ciò che si sa dei branch di un remoto sta in `refs/remotes`, e i branch dell'utente altrove. Un repository preparato
//! da altri può però farli coincidere, in un verso o nell'altro: allora scaricando, inviando o togliendo un remoto
//! cambierebbero quelli dell'utente.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::known_references::{KnownReferences, REMOTES};
use crate::remotes::read_remote_names;
use crate::runner::Git;
use crate::settings::{Setting, read_settings};
use crate::work_file::folded;

/// Da chiamare prima di tutto ciò che può scrivere in `refs/remotes`. Restituisce quelli che ci sono già.
pub async fn check_kept_apart(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<KnownReferences, GitError> {
    let elsewhere = |place: &str| GitError::RemoteBranchesElsewhere {
        place: place.to_owned(),
    };
    // Un riferimento può essere solo il nome di un altro, come `origin/HEAD`, e git scriverebbe in quello.
    let reading = git.reading(repository, "for-each-ref", [KnownReferences::FORMAT]);
    let names = reading.output().await?;
    let names = String::from_utf8_lossy(&names);
    let head = read_head_name(&repository.git_dir().join("HEAD"));
    let head = head.as_deref().map(|name| ("HEAD", name));
    let lines = || names.lines().filter_map(|line| line.rsplit_once(' '));
    let pairs = lines().filter_map(|(names, _)| names.split_once(' '));
    let pairs = pairs.filter(|(_, other)| !other.is_empty()).chain(head);
    // Il nome fra quelli dei remoti, e quello dell'utente.
    let shared = pairs.filter_map(|(name, other)| {
        match (name.starts_with(REMOTES), other.starts_with(REMOTES)) {
            (true, false) => Some((name, other)),
            (false, true) => Some((other, name)),
            _ => None,
        }
    });
    let shared: Vec<_> = shared.collect();
    if !shared.is_empty() {
        let written = read_written_places(git, repository).await?;
        let is_written = |name: &str| written.iter().any(|it| folded(name).starts_with(it));
        if let Some((_, own)) = shared.iter().find(|(remote, _)| is_written(remote)) {
            return Err(elsewhere(own));
        }
    }
    let folder = repository.common_dir().join("refs");
    let link = tokio::task::spawn_blocking(move || find_link(&folder)).await;
    match link.map_err(io::Error::other).flatten() {
        Ok(None) => Ok(KnownReferences::parse(&names)),
        Ok(Some(link)) => Err(elsewhere(&link.to_string_lossy())),
        Err(error) => Err(GitError::file(repository.common_dir(), error)),
    }
}

/// Da chiamare prima di collegarsi a un remoto. I branch di `team/fork` stanno in una cartella di `team`: se ci sono
/// tutti e due, chi può creare il branch `fork/main` nel primo farebbe passare i suoi commit per il `main` del secondo.
pub async fn check_own_folder(
    git: &Git,
    repository: &RepositoryLayout,
    remote: &str,
) -> Result<(), GitError> {
    let folder = |name: &str| format!("{}/", folded(name));
    let own = folder(remote);
    let overlaps = |name: &String| {
        let other = folder(name);
        name.as_str() != remote && (other.starts_with(&own) || own.starts_with(&other))
    };
    let names = read_remote_names(git, repository, |names| names.iter().any(overlaps)).await?;
    match names.into_iter().find(overlaps) {
        Some(other) => Err(GitError::RemotesOverlap {
            remote: remote.to_owned(),
            other,
        }),
        None => Ok(()),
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

/// Dove git scrive ciò che riceve. Altri programmi possono tenere fra i remoti dei nomi loro: `repo`, con cui si
/// scarica Android, ci mette quello della versione scelta, che può essere un tag.
async fn read_written_places(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<String>, GitError> {
    let mut places = Vec::new();
    for Setting { key, value, .. } in read_settings(git, repository).await? {
        let Some((name, field)) = key
            .strip_prefix("remote.")
            .and_then(|key| key.rsplit_once('.'))
        else {
            continue;
        };
        places.push(folded(&format!("{REMOTES}{name}/")));
        if let Some((_, place)) = value.split_once(':').filter(|_| field == "fetch") {
            let start = place.split('*').next().unwrap_or(place);
            places.push(folded(start));
        }
    }
    Ok(places)
}

/// Un collegamento che porta altrove, fra le cartelle e i file che questa cartella contiene. Uno che comincia con
/// `refs/` per git è solo il nome di un altro riferimento.
fn find_link(folder: &Path) -> io::Result<Option<PathBuf>> {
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
            if kind.is_symlink() && !std::fs::read_link(&path)?.starts_with("refs") {
                return Ok(Some(path));
            }
            if kind.is_dir() {
                folders.push(path);
            }
        }
    }
    Ok(None)
}
