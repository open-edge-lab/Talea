//! Dove mettere un programma perché git lo possa avviare.

use std::io;
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;
use tempfile::{Builder, TempDir};

/// Separa le cartelle in cui si cercano i programmi: chi lo ha nel nome non si può indicare.
const SEPARATOR: char = if cfg!(windows) { ';' } else { ':' };

/// Di solito la cartella temporanea. Su Linux può essere montata in modo da non avviare nulla: allora quella di git, da cui
/// partono anche gli hook. Niente se non va bene nessuna delle due.
pub fn find_program_folder(repository: &RepositoryLayout) -> Option<PathBuf> {
    let candidates = [std::env::temp_dir(), repository.git_dir().to_owned()];
    first_suitable(candidates, can_start_programs)
}

fn first_suitable(
    candidates: impl IntoIterator<Item = PathBuf>,
    can_start: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let is_nameable = |place: &Path| !place.to_string_lossy().contains(SEPARATOR);
    let mut candidates = candidates.into_iter();
    candidates.find(|place| is_nameable(place) && can_start(place))
}

/// Sparisce con il valore restituito.
pub fn create_folder_in(place: &Path) -> io::Result<TempDir> {
    Builder::new().prefix("talea-merge-").tempdir_in(place)
}

#[cfg(windows)]
pub fn write_program(place: &Path, content: &str) -> io::Result<()> {
    std::fs::write(place, content)
}

#[cfg(unix)]
pub fn write_program(place: &Path, content: &str) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = std::fs::File::options()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(place)?;
    file.write_all(content.as_bytes())
}

#[cfg(windows)]
fn can_start_programs(place: &Path) -> bool {
    place.is_dir()
}

/// Il permesso di un file non basta: può impedirlo il disco.
#[cfg(unix)]
fn can_start_programs(place: &Path) -> bool {
    use rustix::fs::{Access, access};

    create_folder_in(place).is_ok_and(|folder| {
        let trial = folder.path().join("trial");
        write_program(&trial, "").is_ok() && access(&trial, Access::EXEC_OK).is_ok()
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{SEPARATOR, can_start_programs, first_suitable};

    #[test]
    fn a_folder_where_programs_do_not_start_is_skipped() {
        let [temporary, git] = ["temporary", "git"].map(PathBuf::from);
        let candidates = || [temporary.clone(), git.clone()];
        let found = first_suitable(candidates(), |_| true);
        assert_eq!(found.as_ref(), Some(&temporary));
        let found = first_suitable(candidates(), |place| place == git);
        assert_eq!(found.as_ref(), Some(&git));
        assert_eq!(first_suitable(candidates(), |_| false), None);
        // Le cartelle in cui cercare i programmi si scrivono una dopo l'altra.
        let odd = PathBuf::from(format!("a{SEPARATOR}b"));
        assert_eq!(first_suitable([odd], |_| true), None);
    }

    #[test]
    fn looking_leaves_nothing_behind() {
        let folder = tempfile::tempdir().unwrap();
        assert!(can_start_programs(folder.path()));
        assert!(!can_start_programs(&folder.path().join("missing")));
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }
}
