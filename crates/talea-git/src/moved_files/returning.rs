//! File che Talea stava sostituendo quando è stata chiusa.

use std::path::Path;

use talea_core::RepositoryLayout;

use super::abandoned::Abandoned;
use super::journal::Journal;
use super::{Returning, put_back_one};
use crate::work_file::is_missing;

/// Rimette al loro posto i file che Talea stava sostituendo quando è stata chiusa. Dove intanto c'è altro, resta quello.
///
/// Conta solo ciò che ha segnato Talea. Non tocca i file di un'altra Talea che sta ancora lavorando. Fra loro può esserci
/// un hook: va chiamata prima di guardare quali programmi possono partire.
pub fn return_moved_files(repository: &RepositoryLayout, journal: &Journal) {
    if !matches!(repository, RepositoryLayout::WorkTree { .. }) {
        return;
    }
    let abandoned = journal.abandoned();
    for record in abandoned.filter_map(|record| record.found_in(repository)) {
        return_from(repository, record);
    }
}

fn return_from(repository: &RepositoryLayout, mut record: Abandoned) {
    let is_returning = record.return_to == Returning::ToTheirPlace && !record.is_finished;
    let (mut count, mut has_failed) = (0, false);
    for (number, path) in record.moved.iter().filter(|_| is_returning) {
        let places = record
            .folders()
            .map(|folder| folder.join(number.to_string()));
        let mut files = places.filter(|place| is_file(place));
        let Some(now) = files.next() else {
            continue;
        };
        if is_missing(repository, path) {
            match put_back_one(&now, &repository.root().join(path.as_str())) {
                Ok(()) => count += 1,
                Err(error) => {
                    tracing::warn!(%error, %path, "a moved file was left there");
                    has_failed = true;
                }
            }
        }
    }
    if count > 0 {
        tracing::warn!(count, "files went back to their place");
    }
    if has_failed {
        // Ci riproverà.
        return;
    }
    if is_returning && let Err(error) = record.finish() {
        tracing::warn!(%error, record = %record.path().display(), "moved files can still come back");
    }
    record.forget();
}

fn is_file(place: &Path) -> bool {
    place.symlink_metadata().is_ok_and(|found| !found.is_dir())
}

#[cfg(test)]
mod tests;
