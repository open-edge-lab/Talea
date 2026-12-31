//! Un file pronto per la cartella, prima di metterlo al suo posto.

use std::fs::File;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use talea_core::{RepositoryLayout, RepositoryPath};
use tempfile::{NamedTempFile, TempPath};

use crate::error::GitError;
use crate::moved_files::{Journal, MovedFiles};
use crate::object_id::ObjectId;
use crate::registered::Registered;
use crate::replacing::{self, create_beside, give_place, pause, remove_forgotten, saved_meanwhile};
use crate::runner::{ChangingGit, Git, Reading};
use crate::staged_file::SUBMODULE;
use crate::stamps::{Stamp, Stamps, read_stamp};
use crate::work_file::{
    WorkFile, leave_place, link, make_folder_for, remove_empty_folders, set_permissions,
};

/// Modi con cui git registra un collegamento, e un file che si può eseguire.
const LINK: &str = "120000";
const EXECUTABLE: &str = "100755";

#[derive(Debug)]
pub enum NewFile {
    Missing,
    Regular(NamedTempFile<File>),
    Link(PathBuf),
    /// Un submodule. Di lui lo stage ricorda solo il commit: i suoi file restano come sono.
    Folder,
}

impl NewFile {
    /// Come git scriverebbe ciò che lo stage registra per un file. Fino a [`Self::put`] nella cartella non cambia
    /// nulla.
    pub(crate) async fn of(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
        registered: Option<&Registered>,
    ) -> Result<Self, GitError> {
        let Some(Registered { mode, object }) = registered else {
            return Ok(Self::Missing);
        };
        if mode == SUBMODULE {
            return Ok(Self::Folder);
        }
        if mode == LINK && are_links_supported(git.reader(), repository).await {
            let target = read_blob(git.reader(), repository, *object);
            return Ok(Self::Link(path_from(&target.output().await?)));
        }
        if mode == LINK {
            // Dove il sistema non li ha, git scrive un file che dice dove porterebbe.
            return Self::copy_of(git.reader(), repository, *object, false).await;
        }
        // Con dei filtri che l'utente non ha approvato il file non sarebbe quello che si aspetta.
        if !git.is_trusted(repository).await {
            return Err(GitError::SettingsWouldChange);
        }
        let arguments = [
            "--filters".to_owned(),
            format!("--path={path}"),
            object.to_string(),
        ];
        let reading = git.reader().reading(repository, "cat-file", arguments);
        write(repository, reading.of_work_files(), mode == EXECUTABLE).await
    }

    /// Un file con proprio questo contenuto, senza passare dai filtri.
    pub(crate) async fn copy_of(
        git: &Git,
        repository: &RepositoryLayout,
        object: ObjectId,
        is_executable: bool,
    ) -> Result<Self, GitError> {
        write(
            repository,
            read_blob(git, repository, object),
            is_executable,
        )
        .await
    }

    /// Prende il posto di un file, se è ancora quello visto. Se no non cambia nulla. Si può rifare.
    pub(crate) fn put<'a>(
        &self,
        journal: &Journal,
        repository: &'a RepositoryLayout,
        path: &'a RepositoryPath,
        seen: &'a Stamps,
    ) -> Result<Exchange<'a>, GitError> {
        let place = repository.root().join(path.as_str());
        let found = WorkFile::find(repository.root(), path);
        if found == WorkFile::Obstructed {
            // Seguendolo si scriverebbe altrove.
            let file = path.to_string();
            return Err(GitError::Obstructed { file });
        }
        let is_folder = found == WorkFile::Folder;
        let mut exchange = Exchange {
            repository,
            path,
            seen,
            before: MovedFiles::irreplaceable(journal),
            placed: Placed::Nothing,
            written: None,
        };
        exchange.written = match self {
            Self::Missing if is_folder => None,
            Self::Missing => exchange.make(|| Ok(None))?,
            Self::Folder if is_folder => read_stamp(&place),
            Self::Folder => {
                make_folder_for(&place)?;
                let written =
                    exchange.make(|| std::fs::create_dir(&place).map(|()| read_stamp(&place)))?;
                exchange.placed = Placed::Folder;
                written
            }
            Self::Link(target) => {
                make_room(&place, is_folder)?;
                exchange.make(|| link(target, &place).map(|()| read_stamp(&place)))?
            }
            Self::Regular(file) => {
                make_room(&place, is_folder)?;
                // Fra i dati di git avrebbe i permessi di quella cartella, e può essere un altro disco.
                let near = exchange.before.create_beside(repository, path);
                let near = near.and_then(|near| fill(near, file));
                let near = near.map_err(|error| GitError::file(&place, error))?;
                // Prima di dargli il posto: da lì in poi ci può scrivere l'utente.
                let written = read_stamp(&near);
                exchange.make(|| give_place(&near, &place).map(|()| written))?
            }
        };
        if exchange.written.is_none() {
            remove_empty_folders(repository.root(), &place);
        }
        Ok(exchange)
    }
}

/// Che cosa c'è di nuovo nella cartella.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placed {
    /// Tutto è rimasto com'era.
    Nothing,
    /// Una cartella vuota, per un submodule.
    Folder,
    /// Un file, o un posto vuoto.
    File,
}

/// Un file che lascia il posto a un altro. Finché esiste questo valore è ancora da parte.
#[derive(Debug)]
pub(crate) struct Exchange<'a> {
    repository: &'a RepositoryLayout,
    path: &'a RepositoryPath,
    /// Quando era stato scritto quello di prima.
    seen: &'a Stamps,
    before: MovedFiles,
    placed: Placed,
    /// Quando è stato scritto quello nuovo. Manca se non ce n'è uno.
    written: Stamp,
}

impl Exchange<'_> {
    /// Da chiamare appena lo stage è cambiato: anche se Talea si chiude adesso, il file di prima non deve più tornare.
    pub(crate) fn finish(&mut self) {
        self.before.finish();
    }

    /// Dice quando è stato scritto il file nuovo. Niente se è tornato quello di prima: chi lo teneva aperto ci ha scritto
    /// anche dopo, ed è come se lo salvasse adesso. Più tardi si chiama, più è sicuro.
    pub(crate) fn settle(mut self) -> Option<Stamps> {
        if !self.before.are_as_seen(self.seen) {
            let place = self.repository.root().join(self.path.as_str());
            let freed = self.remove_new(&place);
            // Se intanto è stato salvato anche quello nuovo resta lui, e questo dove si trova.
            self.before.put_back();
            if freed.is_ok() {
                return None;
            }
        }
        Some(self.stamps())
    }

    /// Rimette subito il file di prima. Se intanto qualcuno ha scritto in quello nuovo resta lui, e questo dice quando
    /// lo aveva scritto Talea.
    pub(crate) fn take_back(mut self) -> Result<(), Stamps> {
        let place = self.repository.root().join(self.path.as_str());
        if self.remove_new(&place).is_err() {
            return Err(self.stamps());
        }
        remove_empty_folders(self.repository.root(), &place);
        self.before.put_back();
        Ok(())
    }

    /// Libera il posto, se nessun altro ci ha messo mano.
    fn remove_new(&self, place: &Path) -> Result<(), GitError> {
        match self.placed {
            Placed::Nothing => Ok(()),
            // Se non è più vuota non si elimina.
            Placed::Folder => {
                std::fs::remove_dir(place).map_err(|error| GitError::file(place, error))
            }
            Placed::File => replacing::remove(place, self.written),
        }
    }

    fn stamps(&self) -> Stamps {
        Stamps::one(self.path.clone(), self.written)
    }

    /// Toglie dal suo posto il file di prima, e chiama subito `put`, che ci mette l'altro e dice quando è stato scritto.
    /// Se Talea si chiude nel mezzo quello di prima torna: può contenere ciò che l'utente ha scritto, e che non è in
    /// nessun commit.
    fn make(&mut self, put: impl FnOnce() -> io::Result<Stamp>) -> Result<Stamp, GitError> {
        let Self {
            repository,
            path,
            seen,
            before,
            ..
        } = self;
        let place = repository.root().join(path.as_str());
        before.take(repository, [*path])?;
        if !before.are_as_seen(seen) {
            before.put_back();
            return Err(saved_meanwhile(&place));
        }
        match pause().and_then(|()| put()) {
            // Chi lo teneva già aperto ha potuto scriverci anche dopo: vale quello.
            Ok(written) if !before.are_as_seen(seen) => {
                let freed = replacing::remove(&place, written);
                before.put_back();
                freed.and(Err(saved_meanwhile(&place)))
            }
            Ok(written) => {
                self.placed = Placed::File;
                Ok(written)
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(saved_meanwhile(&place)),
            Err(error) => {
                before.put_back();
                Err(GitError::file(&place, error))
            }
        }
    }
}

/// Copia un file pronto in quello che ne prenderà il posto.
fn fill(mut near: NamedTempFile<File>, ready: &NamedTempFile<File>) -> io::Result<TempPath> {
    let mut content = File::open(ready.path())?;
    io::copy(&mut content, &mut near)?;
    let permissions = content.metadata()?.permissions();
    near.as_file().set_permissions(permissions)?;
    // Su Windows un file aperto non cambia nome, e la sua data può cambiare ancora.
    Ok(near.into_temp_path())
}

fn read_blob<'a>(git: &'a Git, repository: &'a RepositoryLayout, object: ObjectId) -> Reading<'a> {
    git.reading(repository, "cat-file", ["blob", &object.to_string()])
}

/// Fra i dati di git: nella cartella, finché non è pronto, sembrerebbe un file nuovo del progetto.
async fn write(
    repository: &RepositoryLayout,
    reading: Reading<'_>,
    is_executable: bool,
) -> Result<NewFile, GitError> {
    let folder = repository.git_dir();
    remove_forgotten(folder);
    let mut file = create_beside(folder).map_err(|error| GitError::file(folder, error))?;
    let mut written = Ok(());
    let reading = reading.of_real_objects().of_any_size();
    reading
        .stream(|part| {
            if written.is_ok() {
                written = file.write_all(part);
            }
        })
        .await?;
    written
        .and_then(|()| set_permissions(file.as_file(), is_executable))
        .map_err(|error| GitError::file(file.path(), error))?;
    Ok(NewFile::Regular(file))
}

/// Una cartella rimasta vuota lascia il posto.
fn make_room(place: &Path, is_folder: bool) -> Result<(), GitError> {
    if is_folder && !leave_place(place) {
        let place = place.display();
        let reason = format!("a folder with other files is in the place of {place}");
        return Err(GitError::Outdated { reason });
    }
    make_folder_for(place)
}

async fn are_links_supported(git: &Git, repository: &RepositoryLayout) -> bool {
    let arguments = ["--type=bool", "--get", "core.symlinks"];
    let answer = git.reading(repository, "config", arguments).output().await;
    // Senza l'impostazione valgono, e lo dice un errore.
    answer.map_or(true, |answer| answer.trim_ascii() != b"false")
}

#[cfg(unix)]
fn path_from(target: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::OsStr::from_bytes(target).into()
}

#[cfg(not(unix))]
fn path_from(target: &[u8]) -> PathBuf {
    String::from_utf8_lossy(target).into_owned().into()
}
