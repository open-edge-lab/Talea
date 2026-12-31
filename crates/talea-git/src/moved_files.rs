//! File di lavoro tolti dal loro posto un attimo prima di sostituirli.
//!
//! Fra il momento in cui si controlla un file e quello in cui git lo riscrive passano decine di millisecondi, e un
//! editor può salvarlo proprio allora. Spostandolo, invece, o la nuova versione è già lì dentro, e si nota, o arriverà
//! come un file nuovo, su cui git non scrive.

mod record;
#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use talea_core::{RepositoryLayout, RepositoryPath};
use tempfile::{Builder, NamedTempFile, TempDir};

use self::record::Record;
pub use self::record::{LeftAside, return_moved_files};
use crate::error::GitError;
use crate::replacing;
use crate::stamps::{Stamps, read_stamp};
use crate::work_file::{self, is_work_file};

const PREFIX: &str = ".talea-moved-";

const IGNORING: &str = ".gitignore";

/// Per quanto resta ciò che non è potuto tornare al suo posto. Quanto git tiene ciò che nessuno indica più.
const TIME_TO_LOOK_FOR_THEM: Duration = Duration::from_hours(14 * 24);

/// Spariscono con questo valore, se prima non tornano al loro posto.
#[derive(Debug, Default)]
pub struct MovedFiles {
    /// Di solito una, fra i dati di git. Se quelli stanno su un altro disco, anche una accanto ai file.
    folders: Vec<Folder>,
    files: Vec<MovedFile>,
    return_to: Returning,
}

/// Che cosa succede ai file spostati se Talea si chiude prima di aver finito.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Returning {
    /// L'utente ne ritrova da sé una copia, per esempio in uno stash.
    #[default]
    Elsewhere,
    /// Tornano al loro posto. Se intanto lì c'è altro non servono più.
    ToTheirPlace,
    /// Come sopra, ma non sono in nessun altro posto: anche se non possono tornare qualcuno li deve ritrovare.
    Irreplaceable,
}

#[derive(Debug)]
struct Folder {
    folder: TempDir,
    /// Si libera dopo che la cartella è sparita: nessun altro deve credere che i suoi file aspettino di tornare.
    record: Option<Record>,
}

#[derive(Debug)]
struct MovedFile {
    path: RepositoryPath,
    place: PathBuf,
    /// Dove si trova adesso.
    now: PathBuf,
}

impl MovedFiles {
    /// Se Talea si chiude prima di aver finito, i file tornano al loro posto con [`return_moved_files`]. Per chi non ne
    /// ha una copia che l'utente ritrova da sé, come uno stash.
    pub fn recorded() -> Self {
        Self::returning(Returning::ToTheirPlace)
    }

    /// Come [`Self::recorded`], per ciò che può aver scritto l'utente. Se non può tornare, [`return_moved_files`] dice
    /// dove si trova.
    pub fn irreplaceable() -> Self {
        Self::returning(Returning::Irreplaceable)
    }

    fn returning(return_to: Returning) -> Self {
        Self {
            folders: Vec::new(),
            files: Vec::new(),
            return_to,
        }
    }

    /// Il cambiamento per cui si erano spostati è riuscito: anche se Talea si chiude adesso, non devono più tornare.
    pub fn finish(&mut self) {
        for Folder { record, .. } in &mut self.folders {
            if let Some(Err(error)) = record.as_mut().map(Record::finish) {
                tracing::warn!(%error, "the record of the moved files does not say that they are not needed");
            }
        }
    }

    /// Sposta dei file. Quelli che non ci sono non contano. Se uno non si può spostare, per esempio perché un altro
    /// programma lo tiene aperto, si va avanti con gli altri. L'errore è il primo che si è incontrato.
    pub fn take<'a>(
        &mut self,
        repository: &RepositoryLayout,
        files: impl IntoIterator<Item = &'a RepositoryPath>,
    ) -> Result<(), GitError> {
        let mut outcome = Ok(());
        for path in files {
            if !is_work_file(repository, path) {
                continue;
            }
            let place = repository.root().join(path.as_str());
            match self.move_away(repository, path, &place) {
                Ok(now) => self.files.push(MovedFile {
                    path: path.clone(),
                    place,
                    now,
                }),
                Err(error) => outcome = outcome.and(Err(GitError::file(&place, error))),
            }
        }
        outcome
    }

    fn move_away(
        &mut self,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
        place: &Path,
    ) -> io::Result<PathBuf> {
        #[cfg(feature = "faults")]
        crate::faults::before_writing()?;
        let number = self.files.len();
        let mut moved = Err(ErrorKind::CrossesDevices.into());
        for (index, candidate) in [repository.git_dir(), repository.root()]
            .into_iter()
            .enumerate()
        {
            let Folder { folder, record } = self.folder(index, candidate)?;
            if let Some(record) = record {
                record.add(number, path)?;
            }
            let now = folder.path().join(number.to_string());
            moved = std::fs::rename(place, &now).map(|()| now);
            if !matches!(&moved, Err(error) if error.kind() == ErrorKind::CrossesDevices) {
                break;
            }
        }
        moved
    }

    /// La cartella con questo numero. Se manca nasce adesso, in `place`.
    fn folder(&mut self, index: usize, place: &Path) -> io::Result<&mut Folder> {
        if index == self.folders.len() {
            remove_old_ones(place);
            let folder = Builder::new().prefix(PREFIX).tempdir_in(place)?;
            if index > 0 {
                // Fra i file del progetto: `git add` prenderebbe anche questi.
                std::fs::write(folder.path().join(IGNORING), "*\n")?;
            }
            let record = match self.return_to {
                Returning::Elsewhere => None,
                Returning::ToTheirPlace => Some(Record::create(folder.path(), false)?),
                Returning::Irreplaceable => Some(Record::create(folder.path(), true)?),
            };
            self.folders.push(Folder { folder, record });
        }
        Ok(&mut self.folders[index])
    }

    /// Crea accanto a un file quello che prenderà il suo posto. Finché non lo prende sembra un file nuovo dell'utente:
    /// se Talea si chiude prima, lo toglie [`return_moved_files`].
    pub fn create_beside(
        &mut self,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
    ) -> io::Result<NamedTempFile<File>> {
        let Folder { record, .. } = self.folder(0, repository.git_dir())?;
        let (folder, _) = path.as_str().rsplit_once('/').unwrap_or_default();
        let place = repository.root().join(folder);
        replacing::create_named(&place, |name| match record {
            Some(record) => record.announce(&format!("{folder}/{name}")),
            None => Ok(()),
        })
    }

    /// Vero se nessuno è stato salvato da allora.
    pub fn are_as_seen(&self, seen: &Stamps) -> bool {
        self.files.iter().all(|file| file.is_as_seen(seen))
    }

    /// Toglie le cartelle rimaste vuote.
    pub fn remove_empty_folders(&self, root: &Path) {
        for file in &self.files {
            work_file::remove_empty_folders(root, &file.place);
        }
    }

    /// Rimette al loro posto quelli salvati da allora: gli altri li ha già visti chi li toglie.
    pub fn put_newer_back(&mut self, seen: &Stamps) {
        let files = std::mem::take(&mut self.files).into_iter();
        let (seen, newer): (Vec<_>, Vec<_>) = files.partition(|file| file.is_as_seen(seen));
        self.files = newer;
        self.put_back();
        self.files = seen;
    }

    /// Rimette i file al loro posto. Se intanto ne è comparso un altro resta quello, che è più recente.
    pub fn put_back(&mut self) {
        let mut is_whole = true;
        for MovedFile { place, now, .. } in self.files.drain(..) {
            if let Err(error) = put_back_one(&now, &place) {
                tracing::error!(%error, place = %place.display(), "a file did not go back to its place");
                is_whole = false;
            }
        }
        if !is_whole {
            self.keep_folders();
        }
    }

    /// Meglio lasciarli lì che eliminarli.
    fn keep_folders(&mut self) {
        for Folder { folder, .. } in self.folders.drain(..) {
            let folder = folder.keep();
            tracing::error!(folder = %folder.display(), "some files of the user are still here");
        }
    }
}

impl Drop for MovedFiles {
    fn drop(&mut self) {
        // Chi li ha spostati si è interrotto a metà.
        if std::thread::panicking() {
            self.keep_folders();
        }
    }
}

impl MovedFile {
    fn is_as_seen(&self, seen: &Stamps) -> bool {
        !seen.knows(&self.path) || seen.of_file(&self.path) == read_stamp(&self.now)
    }
}

/// Toglie le cartelle rimaste da un'altra volta, per esempio perché Talea è stata chiusa di forza. Se non ci riesce ci
/// riproverà.
fn remove_old_ones(place: &Path) {
    for folder in our_folders(place) {
        let written = folder.metadata().and_then(|found| found.modified()).ok();
        let age = written.and_then(|written| written.elapsed().ok());
        if age.is_some_and(|age| age > TIME_TO_LOOK_FOR_THEM) {
            tracing::info!(folder = %folder.display(), "nobody looked for these files");
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// Le cartelle con questo nome. Un collegamento non conta: porterebbe altrove.
fn our_folders(place: &Path) -> Vec<PathBuf> {
    let Ok(entries) = place.read_dir() else {
        return Vec::new();
    };
    let ours = entries.flatten().filter(|entry| {
        let is_ours = entry.file_name().to_string_lossy().starts_with(PREFIX);
        is_ours && entry.file_type().is_ok_and(|kind| kind.is_dir())
    });
    ours.map(|entry| entry.path()).collect()
}

fn put_back_one(now: &Path, place: &Path) -> io::Result<()> {
    if let Some(folder) = place.parent() {
        std::fs::create_dir_all(folder)?;
    }
    match place.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => std::fs::rename(now, place),
        Err(error) => Err(error),
        Ok(_) => Err(ErrorKind::AlreadyExists.into()),
    }
}
