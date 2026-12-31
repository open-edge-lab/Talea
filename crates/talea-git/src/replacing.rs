//! Sostituire o togliere un file dell'utente, solo se è ancora quello che si è guardato.
//!
//! Fra l'ultimo controllo e la sostituzione passano dei microsecondi, e un editor può salvare proprio allora. Perciò
//! prima lo si sposta: da lì in poi o la nuova versione è già lì dentro, e si nota, o arriva come un file nuovo, che
//! non si copre.

use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::{Builder, NamedTempFile};

use crate::error::GitError;
use crate::stamps::{Stamp, read_stamp};
use crate::work_file;

/// File che per un attimo stanno accanto a quelli dell'utente.
const PREFIX: &str = ".talea-";

/// Nessuno ci mette tanto, neppure scaricando un file enorme.
const TIME_TO_COMPLETE: Duration = Duration::from_hours(24);

/// File da completare, prima di dargli il posto di un altro. Nasce come uno qualsiasi: su Unix con i permessi che
/// l'utente ha scelto per i file nuovi, su Windows senza gli attributi di quelli temporanei.
pub fn create_beside(folder: &Path) -> io::Result<NamedTempFile<File>> {
    let mut builder = Builder::new();
    builder
        .prefix(PREFIX)
        .make_in(folder, |path| File::create_new(path))
}

/// Come [`create_beside`], ma dice che nome avrà prima di crearlo.
pub fn create_named(
    folder: &Path,
    mut announce: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<NamedTempFile<File>> {
    let mut builder = Builder::new();
    builder.prefix(PREFIX).make_in(folder, |path| {
        let name = path.file_name().unwrap_or_default();
        announce(&name.to_string_lossy())?;
        File::create_new(path)
    })
}

/// Vero se un file ha il nome di quelli da completare.
pub fn is_unfinished(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.starts_with(PREFIX)
}

/// Toglie i file da completare rimasti da un'altra volta, perché Talea è stata chiusa di colpo. Solo da una cartella in
/// cui nessun altro userebbe quei nomi, come quella dei dati di git.
pub fn remove_forgotten(folder: &Path) {
    for entry in folder.read_dir().into_iter().flatten().flatten() {
        let is_ours = is_unfinished(&entry.file_name().to_string_lossy());
        let found = entry.metadata().ok().filter(std::fs::Metadata::is_file);
        let written = found.and_then(|found| found.modified().ok());
        let age = written.and_then(|written| written.elapsed().ok());
        if is_ours && age.is_some_and(|age| age > TIME_TO_COMPLETE) {
            // Se non ci riesce ci riproverà.
            let _ = std::fs::remove_file(entry.path());
        }
    }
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
pub fn pause() -> io::Result<()> {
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
struct Aside {
    now: PathBuf,
    /// Vero se torna, o se resta qui perché non può tornare.
    is_kept: bool,
}

impl Aside {
    /// Niente se al suo posto non c'è nulla.
    fn take(place: &Path) -> io::Result<Option<Self>> {
        if place.symlink_metadata().is_ok_and(|found| found.is_dir()) {
            return Err(ErrorKind::IsADirectory.into());
        }
        let folder = place.parent().unwrap_or(place);
        let mut builder = Builder::new();
        // Nella stessa cartella: altrove potrebbe essere un altro disco. Un file dell'utente non è provvisorio: su Windows
        // chi lo tratta così gli toglie gli attributi, e un collegamento a una cartella non lo sa eliminare.
        let builder = builder.prefix(PREFIX).disable_cleanup(true);
        let moved = builder.make_in(folder, |path| std::fs::rename(place, path));
        match moved {
            Ok(moved) => Ok(Some(Self {
                now: moved.path().to_owned(),
                is_kept: false,
            })),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn stamp(&self) -> Stamp {
        read_stamp(&self.now)
    }

    /// Torna al suo posto, se intanto non ne è comparso un altro.
    fn put_back(self, place: &Path) {
        self.leave_to(|now| move_back(now, place));
    }

    /// Torna al suo posto, che ora ha un file di cui il contenuto si conosce.
    fn take_place_back(self, place: &Path) {
        self.leave_to(|now| std::fs::rename(now, place));
    }

    fn leave_to(mut self, back: impl FnOnce(&Path) -> io::Result<()>) {
        self.is_kept = true;
        if let Err(error) = back(&self.now) {
            // Meglio lasciarlo lì che eliminarlo.
            tracing::error!(%error, now = %self.now.display(), "a file of the user did not go back to its place");
        }
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        if self.is_kept {
            return;
        }
        if let Err(error) = work_file::remove_one(&self.now) {
            tracing::warn!(%error, now = %self.now.display(), "a replaced file is still beside the new one");
        }
    }
}

/// Dà a un file completo il nome che deve avere. Se quel nome è già preso fallisce.
pub fn give_place(new: &Path, place: &Path) -> io::Result<()> {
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

/// Rimette al suo posto un file dell'utente. Se intanto lì ne è comparso un altro fallisce, e questo resta dov'è.
pub fn move_back(now: &Path, place: &Path) -> io::Result<()> {
    if work_file::is_link(now) {
        // Non è un testo che si possa perdere, e non tutti i dischi gli danno due nomi.
        return match place.symlink_metadata() {
            Err(error) if error.kind() == ErrorKind::NotFound => std::fs::rename(now, place),
            Err(error) => Err(error),
            Ok(_) => Err(ErrorKind::AlreadyExists.into()),
        };
    }
    give_place(now, place)?;
    // Se l'altro nome non si riesce a togliere il file è comunque tornato.
    if let Err(error) = work_file::remove(now) {
        tracing::warn!(%error, now = %now.display(), "a file that went back still has its other name");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
