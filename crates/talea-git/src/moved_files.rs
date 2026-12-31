//! File di lavoro tolti dal loro posto un attimo prima di sostituirli.
//!
//! Fra il momento in cui si controlla un file e quello in cui git lo riscrive passano decine di millisecondi, e un
//! editor può salvarlo proprio allora. Spostandolo, invece, o la nuova versione è già lì dentro, e si nota, o arriverà
//! come un file nuovo, su cui git non scrive.

mod journal;
mod returning;
#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use talea_core::{RepositoryLayout, RepositoryPath};
use tempfile::{Builder, NamedTempFile, TempDir};

pub use self::journal::Journal;
use self::journal::Record;
pub use self::returning::{LeftAside, return_moved_files};
use crate::error::GitError;
use crate::replacing;
use crate::stamps::{Stamps, read_stamp};
use crate::work_file::{self, is_work_file};

const PREFIX: &str = ".talea-moved-";

const IGNORING: &str = ".gitignore";

/// Per quanto resta ciò che non è potuto tornare al suo posto. Quanto git tiene ciò che nessuno indica più.
const TIME_TO_LOOK_FOR_THEM: Duration = Duration::from_hours(14 * 24);

/// Spariscono con questo valore, se prima non tornano al loro posto.
#[derive(Debug)]
pub struct MovedFiles {
    journal: Journal,
    return_to: Returning,
    /// Nascono con il primo file.
    folders: Option<Folders>,
    files: Vec<MovedFile>,
    /// Quanti se n'è provato a spostare: ognuno ha un numero suo, anche se non ci si è riusciti.
    tried: usize,
}

/// Che cosa succede ai file spostati se Talea si chiude prima di aver finito.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Returning {
    /// L'utente ne ritrova da sé una copia, per esempio in uno stash.
    Elsewhere,
    /// Tornano al loro posto. Se intanto lì c'è altro non servono più.
    ToTheirPlace,
    /// Come sopra, ma non sono in nessun altro posto: anche se non possono tornare qualcuno li deve ritrovare.
    Irreplaceable,
}

/// Dove stanno i file spostati. Spariscono in quest'ordine, e per ultimo il registro che ne parla.
#[derive(Debug)]
struct Folders {
    /// Fra i file del progetto, se i dati di git stanno su un altro disco.
    beside: Option<TempDir>,
    /// Fra i dati di git.
    hidden: TempDir,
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
    /// Per file di cui l'utente ritrova da sé una copia, come in uno stash: se Talea si chiude prima di aver finito non
    /// devono tornare.
    pub fn copied_elsewhere(journal: &Journal) -> Self {
        Self::returning(journal, Returning::Elsewhere)
    }

    /// Se Talea si chiude prima di aver finito, i file tornano al loro posto con [`return_moved_files`].
    pub fn recorded(journal: &Journal) -> Self {
        Self::returning(journal, Returning::ToTheirPlace)
    }

    /// Come [`Self::recorded`], per ciò che può aver scritto l'utente. Se non può tornare, [`return_moved_files`] dice
    /// dove si trova.
    pub fn irreplaceable(journal: &Journal) -> Self {
        Self::returning(journal, Returning::Irreplaceable)
    }

    fn returning(journal: &Journal, return_to: Returning) -> Self {
        Self {
            journal: journal.clone(),
            return_to,
            folders: None,
            files: Vec::new(),
            tried: 0,
        }
    }

    /// Il cambiamento per cui si erano spostati è riuscito: anche se Talea si chiude adesso, non devono più tornare.
    pub fn finish(&mut self) {
        let record = self.folders.as_mut().and_then(|it| it.record.as_mut());
        if let Some(Err(error)) = record.map(Record::finish) {
            tracing::warn!(%error, "the record of the moved files does not say that they are not needed");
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
        let number = self.tried;
        self.tried += 1;
        let folders = self.folders(repository)?;
        if let Some(record) = &mut folders.record {
            record.add(number, path)?;
        }
        let now = folders.hidden.path().join(number.to_string());
        match std::fs::rename(place, &now) {
            Err(error) if error.kind() == ErrorKind::CrossesDevices => {
                let now = folders.beside(repository)?.join(number.to_string());
                std::fs::rename(place, &now).map(|()| now)
            }
            moved => moved.map(|()| now),
        }
    }

    fn folders(&mut self, repository: &RepositoryLayout) -> io::Result<&mut Folders> {
        let folders = match self.folders.take() {
            Some(folders) => folders,
            None => Folders::create(repository, &self.journal, self.return_to)?,
        };
        Ok(self.folders.insert(folders))
    }

    /// Crea accanto a un file quello che prenderà il suo posto. Finché non lo prende sembra un file nuovo dell'utente:
    /// se Talea si chiude prima, lo toglie [`return_moved_files`].
    pub fn create_beside(
        &mut self,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
    ) -> io::Result<NamedTempFile<File>> {
        let Folders { record, .. } = self.folders(repository)?;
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
        let Some(Folders {
            beside,
            hidden,
            record,
        }) = self.folders.take()
        else {
            return;
        };
        for folder in beside.into_iter().chain([hidden]) {
            let folder = folder.keep();
            tracing::error!(folder = %folder.display(), "some files of the user are still here");
        }
        if let Some(mut record) = record {
            record.keep();
        }
    }
}

impl Folders {
    fn create(
        repository: &RepositoryLayout,
        journal: &Journal,
        return_to: Returning,
    ) -> io::Result<Self> {
        let git_dir = repository.git_dir();
        remove_old_ones(git_dir);
        let hidden = Builder::new().prefix(PREFIX).tempdir_in(git_dir)?;
        let record = journal.begin(repository, hidden.path(), return_to)?;
        Ok(Self {
            beside: None,
            hidden,
            record,
        })
    }

    /// Una cartella fra i file del progetto, da cui si può spostare un file senza copiarlo.
    fn beside(&mut self, repository: &RepositoryLayout) -> io::Result<&Path> {
        let beside = if let Some(beside) = self.beside.take() {
            beside
        } else {
            if let Some(record) = &mut self.record {
                record.announce_beside()?;
            }
            // Con lo stesso nome dell'altra: se nel progetto c'era già, non è di Talea e ci si ferma.
            let name = self.hidden.path().file_name().unwrap_or(OsStr::new(PREFIX));
            let mut builder = Builder::new();
            let builder = builder.prefix(name).rand_bytes(0);
            let beside = builder.tempdir_in(repository.root())?;
            // `git add` prenderebbe anche questi.
            std::fs::write(beside.path().join(IGNORING), "*\n")?;
            beside
        };
        Ok(self.beside.insert(beside).path())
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

/// Toglie le cartelle rimaste fra i dati di git, di cui nessun registro parla. Se non ci riesce ci riproverà.
fn remove_old_ones(git_dir: &Path) {
    let entries = git_dir.read_dir().into_iter().flatten().flatten();
    for folder in entries.map(|entry| entry.path()) {
        if is_older(&folder) && remove_moved_files(&folder) {
            tracing::info!(folder = %folder.display(), "nobody looked for these files");
        }
    }
}

/// Vero se nessuno lo cerca da molto tempo.
fn is_older(place: &Path) -> bool {
    let written = place.symlink_metadata().and_then(|found| found.modified());
    let age = written.ok().and_then(|written| written.elapsed().ok());
    age.is_some_and(|age| age > TIME_TO_LOOK_FOR_THEM)
}

/// Elimina una cartella di file spostati. Vero se adesso non c'è più. Una con un altro nome non è di Talea, e un
/// collegamento porterebbe altrove.
fn remove_moved_files(folder: &Path) -> bool {
    let Ok(found) = folder.symlink_metadata() else {
        return true;
    };
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    name.starts_with(PREFIX) && found.is_dir() && std::fs::remove_dir_all(folder).is_ok()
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
