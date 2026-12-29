//! Sostituire o togliere un file dell'utente, solo se è ancora quello che si è guardato.
//!
//! Fra l'ultimo controllo e la sostituzione passano dei microsecondi, e un editor può salvare proprio allora. Perciò
//! prima lo si sposta: da lì in poi o la nuova versione è già lì dentro, e si nota, o arriva come un file nuovo, che
//! non si copre.

use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use tempfile::{Builder, NamedTempFile, TempPath};

use crate::error::GitError;
use crate::stamps::{Stamp, read_stamp};
use crate::work_file;

/// File che per un attimo stanno accanto a quelli dell'utente.
const PREFIX: &str = ".talea-";

/// File da completare, prima di dargli il posto di un altro. Nasce come uno qualsiasi: su Unix con i permessi che
/// l'utente ha scelto per i file nuovi, su Windows senza gli attributi di quelli temporanei.
pub fn create_beside(folder: &Path) -> io::Result<NamedTempFile<File>> {
    let mut builder = Builder::new();
    builder
        .prefix(PREFIX)
        .make_in(folder, |path| File::create_new(path))
}

/// Come [`create_beside`], ma su Unix lo può leggere solo l'utente, fin da subito.
pub fn create_private_beside(folder: &Path) -> io::Result<NamedTempFile<File>> {
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut builder = Builder::new();
    builder
        .prefix(PREFIX)
        .make_in(folder, |path| options.open(path))
}

/// Mette `new` al posto di un file. `seen` è quando era stato scritto quello che si è guardato.
pub fn replace(place: &Path, seen: Stamp, new: NamedTempFile<File>) -> Result<(), GitError> {
    // Su Windows un file aperto non cambia nome.
    let (file, new) = new.into_parts();
    drop(file);
    exchange(place, seen, || give_place(&new, place))
}

/// Mette un collegamento al posto di un file.
pub fn replace_with_link(place: &Path, seen: Stamp, target: &Path) -> Result<(), GitError> {
    exchange(place, seen, || work_file::link(target, place))
}

/// Toglie un file o un collegamento, se c'è.
pub fn remove(place: &Path, seen: Stamp) -> Result<(), GitError> {
    exchange(place, seen, || Ok(()))
}

/// `put` trova il posto libero, e non deve coprire ciò che intanto è comparso.
fn exchange(
    place: &Path,
    seen: Stamp,
    put: impl FnOnce() -> io::Result<()>,
) -> Result<(), GitError> {
    let failure = |error| GitError::file(place, error);
    pause().map_err(failure)?;
    let aside = Aside::take(place).map_err(failure)?;
    if aside.as_ref().is_some_and(|aside| aside.stamp() != seen) {
        if let Some(aside) = aside {
            aside.put_back(place);
        }
        return Err(saved_meanwhile(place));
    }
    let outcome = pause().and_then(|()| put());
    let Some(aside) = aside else {
        return outcome.map_err(failure);
    };
    match outcome {
        // Chi lo teneva già aperto ha potuto scriverci anche dopo.
        Ok(()) if aside.stamp() != seen => {
            aside.take_place_back(place);
            Err(saved_meanwhile(place))
        }
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(saved_meanwhile(place)),
        Err(error) => {
            aside.put_back(place);
            Err(failure(error))
        }
    }
}

/// Nelle prove, qui può succedere qualcosa.
// Nel prodotto invece riesce sempre.
#[cfg_attr(not(feature = "faults"), expect(clippy::unnecessary_wraps))]
fn pause() -> io::Result<()> {
    #[cfg(feature = "faults")]
    crate::faults::before_writing()?;
    Ok(())
}

pub fn saved_meanwhile(file: &Path) -> GitError {
    GitError::Outdated {
        reason: format!("{} was saved in the meantime", file.display()),
    }
}

/// File spostato dal suo posto. Sparisce insieme a questo valore: chi l'ha preso lo conosceva già.
struct Aside(TempPath);

impl Aside {
    /// Niente se al suo posto non c'è nulla.
    fn take(place: &Path) -> io::Result<Option<Self>> {
        if place.symlink_metadata().is_ok_and(|found| found.is_dir()) {
            return Err(ErrorKind::IsADirectory.into());
        }
        let folder = place.parent().unwrap_or(place);
        let mut builder = Builder::new();
        // Nella stessa cartella: altrove potrebbe essere un altro disco.
        let builder = builder.prefix(PREFIX);
        let moved = builder.make_in(folder, |path| std::fs::rename(place, path));
        match moved {
            Ok(moved) => Ok(Some(Self(moved.into_temp_path()))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn stamp(&self) -> Stamp {
        read_stamp(&self.0)
    }

    /// Torna al suo posto, se intanto non ne è comparso un altro.
    fn put_back(self, place: &Path) {
        self.leave_to(|now| match place.symlink_metadata() {
            Err(error) if error.kind() == ErrorKind::NotFound => std::fs::rename(now, place),
            Err(error) => Err(error),
            Ok(_) => Err(ErrorKind::AlreadyExists.into()),
        });
    }

    /// Torna al suo posto, che ora ha un file di cui il contenuto si conosce.
    fn take_place_back(self, place: &Path) {
        self.leave_to(|now| std::fs::rename(now, place));
    }

    fn leave_to(self, back: impl FnOnce(&Path) -> io::Result<()>) {
        let now: PathBuf = match self.0.keep() {
            Ok(now) => now,
            Err(error) => error.path.to_path_buf(),
        };
        if let Err(error) = back(&now) {
            // Meglio lasciarlo lì che eliminarlo.
            tracing::error!(%error, now = %now.display(), "a file of the user did not go back to its place");
        }
    }
}

/// Dà a un file completo il nome che deve avere. Se quel nome è già preso fallisce.
fn give_place(new: &Path, place: &Path) -> io::Result<()> {
    // Come `rename`, che però coprirebbe ciò che trova. L'altro nome sparisce subito dopo.
    match std::fs::hard_link(new, place) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => {
            // Su qualche disco un file non può avere due nomi.
            if place.symlink_metadata().is_ok() {
                return Err(ErrorKind::AlreadyExists.into());
            }
            std::fs::rename(new, place)
        }
        linked => linked,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::{Path, PathBuf};

    use super::{Aside, create_beside, give_place, remove, replace};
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
}
