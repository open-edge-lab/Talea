//! File che Talea stava sostituendo quando è stata chiusa.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use talea_core::{RepositoryLayout, RepositoryPath};

use super::journal::{Abandoned, Journal};
use super::{IGNORING, Returning, put_back_one};
use crate::error::GitError;
use crate::replacing::is_unfinished;
use crate::work_file::{folded, is_missing, is_work_file, make_folder_for};

/// Un file dell'utente che non è potuto tornare al suo posto, e che non è in nessun altro.
#[derive(Debug)]
pub struct LeftAside {
    path: RepositoryPath,
    /// Dove si trova adesso.
    now: PathBuf,
    record: Arc<Abandoned>,
}

impl LeftAside {
    /// Dove si trovava.
    pub fn path(&self) -> &RepositoryPath {
        &self.path
    }

    /// Lo porta in un posto libero. Finché non ci riesce, chi riapre il repository lo ritrova.
    pub fn move_to(self, place: &Path) -> Result<(), GitError> {
        make_folder_for(place)?;
        std::fs::rename(&self.now, place).map_err(|error| GitError::file(place, error))?;
        if let Some(record) = Arc::into_inner(self.record) {
            forget_if_empty(record);
        }
        Ok(())
    }
}

/// Rimette al loro posto i file che Talea stava sostituendo quando è stata chiusa, e toglie quelli che non aveva finito
/// di scrivere. Dove intanto c'è altro, resta quello: la risposta dice quali non sono in nessun altro posto.
///
/// Conta solo ciò che ha segnato Talea. Non tocca i file di un'altra Talea che sta ancora lavorando. Fra loro può esserci
/// un hook: va chiamata prima di guardare quali programmi possono partire.
#[must_use]
pub fn return_moved_files(repository: &RepositoryLayout, journal: &Journal) -> Vec<LeftAside> {
    let RepositoryLayout::WorkTree {
        work_tree, git_dir, ..
    } = repository
    else {
        return Vec::new();
    };
    let is_same = |one: &Path, other: &Path| {
        folded(&one.to_string_lossy()) == folded(&other.to_string_lossy())
    };
    let abandoned = journal.abandoned().filter(|record| {
        let git_dir_then = record.folder.parent();
        is_same(&record.root, work_tree) && git_dir_then.is_some_and(|then| is_same(then, git_dir))
    });
    let left = abandoned.flat_map(|record| return_from(repository, record));
    left.collect()
}

fn return_from(repository: &RepositoryLayout, mut record: Abandoned) -> Vec<LeftAside> {
    for path in &record.new {
        if is_unfinished(path.as_str()) && is_work_file(repository, path) {
            // Se resta, è un file nuovo che l'utente vede.
            let _ = std::fs::remove_file(repository.root().join(path.as_str()));
        }
    }
    let (mut count, mut left, mut has_failed) = (0, Vec::new(), false);
    let is_returning = record.return_to != Returning::Elsewhere && !record.is_finished;
    for (number, path) in &record.moved {
        let places = record
            .folders()
            .map(|folder| folder.join(number.to_string()));
        let mut files = places.filter(|place| is_file(place));
        let Some(now) = files.next() else {
            continue;
        };
        if is_returning && is_missing(repository, path) {
            match put_back_one(&now, &repository.root().join(path.as_str())) {
                Ok(()) => count += 1,
                Err(error) => {
                    tracing::warn!(%error, %path, "a moved file was left there");
                    has_failed = true;
                }
            }
        } else if record.return_to == Returning::Irreplaceable {
            left.push((path.clone(), now));
        }
    }
    if count > 0 {
        tracing::warn!(count, "files went back to their place");
    }
    if has_failed {
        // Ci riproverà.
        return Vec::new();
    }
    if is_returning && let Err(error) = record.finish() {
        tracing::warn!(%error, record = %record.path().display(), "moved files can still come back");
    }
    if left.is_empty() {
        forget_if_empty(record);
        return Vec::new();
    }
    let record = Arc::new(record);
    let aside = left.into_iter().map(|(path, now)| LeftAside {
        path,
        now,
        record: Arc::clone(&record),
    });
    aside.collect()
}

fn is_file(place: &Path) -> bool {
    place.symlink_metadata().is_ok_and(|found| !found.is_dir())
}

/// Con ancora un file dentro resta tutto: il suo posto era di un altro, e sparirà con quelli vecchi.
fn forget_if_empty(record: Abandoned) {
    let is_empty = |folder: PathBuf| match folder.read_dir() {
        Ok(entries) => entries.flatten().all(|entry| entry.file_name() == IGNORING),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    };
    if record.folders().all(is_empty) {
        record.remove();
    }
}

#[cfg(test)]
mod tests;
