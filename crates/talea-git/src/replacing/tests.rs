use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::{Aside, create_beside, give_place, remove, remove_forgotten, replace};
use crate::error::GitError;
use crate::stamps::{Stamp, read_stamp};

struct Place {
    folder: tempfile::TempDir,
    file: PathBuf,
}

impl Place {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.txt");
        Self { folder, file }
    }

    fn holding(content: &str) -> (Self, Stamp) {
        let place = Self::new();
        std::fs::write(&place.file, content).unwrap();
        let seen = read_stamp(&place.file);
        (place, seen)
    }

    fn replace(&self, seen: Stamp, content: &str) -> Result<(), GitError> {
        let mut new = create_beside(self.folder.path()).unwrap();
        new.write_all(content.as_bytes()).unwrap();
        replace(&self.file, seen, new)
    }

    /// Il contenuto del file, che dev'essere l'unico nella cartella.
    fn only(&self) -> String {
        let left = std::fs::read_dir(self.folder.path()).unwrap();
        assert_eq!(left.count(), 1);
        std::fs::read_to_string(&self.file).unwrap()
    }
}

/// Un file dell'utente non è un file provvisorio.
#[test]
fn a_file_that_comes_back_keeps_its_attributes() {
    let (place, _) = Place::holding("saved in the meantime");
    let mut permissions = place.file.metadata().unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&place.file, permissions).unwrap();
    place.replace(None, "after").unwrap_err();
    assert_eq!(place.only(), "saved in the meantime");
    assert!(place.file.metadata().unwrap().permissions().readonly());
}

#[test]
fn a_link_to_a_folder_goes_away_like_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let (link, target) = (folder.path().join("link"), folder.path().join("target"));
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("a.txt"), "mine").unwrap();
    talea_testkit::link_folder(&target, &link);
    remove(&link, read_stamp(&link)).unwrap();
    let left: Vec<_> = std::fs::read_dir(folder.path()).unwrap().collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(
        std::fs::read_to_string(target.join("a.txt")).unwrap(),
        "mine"
    );
}

#[test]
fn a_known_file_gives_its_place() {
    let (place, seen) = Place::holding("before");
    place.replace(seen, "after").unwrap();
    assert_eq!(place.only(), "after");
    // Come quelli che Git LFS non lascia cambiare senza averli prenotati.
    let mut permissions = place.file.metadata().unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&place.file, permissions).unwrap();
    place.replace(read_stamp(&place.file), "again").unwrap();
    assert_eq!(place.only(), "again");
    remove(&place.file, read_stamp(&place.file)).unwrap();
    assert!(!place.file.exists());
    remove(&place.file, None).unwrap();
    let empty = Place::new();
    empty.replace(None, "new").unwrap();
    assert_eq!(empty.only(), "new");
}

#[test]
fn a_file_saved_since_stays() {
    let is_outdated = |outcome| matches!(outcome, Err(GitError::Outdated { .. }));
    let (place, seen) = Place::holding("before");
    std::fs::write(&place.file, "saved now").unwrap();
    assert!(is_outdated(place.replace(seen, "after")));
    assert_eq!(place.only(), "saved now");
    assert!(is_outdated(remove(&place.file, seen)));
    assert_eq!(place.only(), "saved now");
    // Quando si è guardato non c'era.
    assert!(is_outdated(place.replace(None, "after")));
    assert_eq!(place.only(), "saved now");
}

#[test]
fn a_name_that_is_taken_is_not_covered() {
    let (place, _) = Place::holding("newer");
    let new = place.folder.path().join("new");
    std::fs::write(&new, "after").unwrap();
    assert!(give_place(&new, &place.file).is_err());
    assert_eq!(std::fs::read_to_string(&place.file).unwrap(), "newer");
    // Nemmeno da quello che c'era prima, che però non si butta.
    let aside = Aside::take(&new).unwrap().unwrap();
    aside.put_back(&place.file);
    assert_eq!(std::fs::read_to_string(&place.file).unwrap(), "newer");
    assert_eq!(std::fs::read_dir(place.folder.path()).unwrap().count(), 2);
}

/// Per un istante il file ha due nomi: alla fine gli resta solo il suo, anche se è in sola lettura.
#[test]
fn a_file_that_goes_back_has_one_name() {
    let (place, _) = Place::holding("mine");
    let mut permissions = place.file.metadata().unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&place.file, permissions).unwrap();
    let aside = Aside::take(&place.file).unwrap().unwrap();
    aside.put_back(&place.file);
    assert_eq!(place.only(), "mine");
    assert!(place.file.metadata().unwrap().permissions().readonly());
}

/// Su Windows un editor può tenere aperto il file in modo che non si possa spostare: allora non cambia nulla.
#[cfg(windows)]
#[test]
fn a_file_held_by_another_program_stays() {
    use std::os::windows::fs::OpenOptionsExt;
    let (place, seen) = Place::holding("before");
    let mut options = std::fs::File::options();
    let held = options.read(true).share_mode(3).open(&place.file).unwrap();
    assert!(matches!(
        place.replace(seen, "after"),
        Err(GitError::File { .. })
    ));
    assert!(matches!(
        remove(&place.file, seen),
        Err(GitError::File { .. })
    ));
    drop(held);
    assert_eq!(place.only(), "before");
}

/// Chi ha già aperto il file continua a scriverci, anche se ha cambiato nome.
#[cfg(unix)]
#[test]
fn a_program_that_holds_the_file_can_still_write() {
    let (place, seen) = Place::holding("before");
    let mut held = std::fs::File::options()
        .append(true)
        .open(&place.file)
        .unwrap();
    let outcome = super::exchange(&place.file, seen, || {
        held.write_all(b", and more")?;
        std::fs::write(&place.file, "after")
    });
    assert!(outcome.is_err());
    assert_eq!(place.only(), "before, and more");
}

#[test]
fn a_folder_is_not_mistaken_for_a_file() {
    let place = Place::new();
    std::fs::create_dir(&place.file).unwrap();
    std::fs::write(place.file.join("inside"), "mine").unwrap();
    assert!(place.replace(None, "after").is_err());
    let inside: &Path = &place.file.join("inside");
    assert_eq!(std::fs::read_to_string(inside).unwrap(), "mine");
}

/// Uno di ieri l'altro non serve più a nessuno, uno di adesso lo sta scrivendo un'altra finestra.
#[test]
fn only_what_was_forgotten_is_removed() {
    let folder = tempfile::tempdir().unwrap();
    let place = |name: &str| folder.path().join(name);
    for name in [".talea-old", ".talea-new", "old"] {
        std::fs::write(place(name), "").unwrap();
    }
    std::fs::create_dir(place(".talea-moved-old")).unwrap();
    for name in [".talea-old", "old"] {
        let file = File::options().write(true).open(place(name)).unwrap();
        let long_ago = SystemTime::now() - Duration::from_hours(48);
        file.set_modified(long_ago).unwrap();
    }
    remove_forgotten(folder.path());
    let is_there = [".talea-old", ".talea-new", "old", ".talea-moved-old"];
    let is_there = is_there.map(|name| place(name).exists());
    assert_eq!(is_there, [false, true, true, true]);
}
