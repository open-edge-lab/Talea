//! Che cosa si trova sul disco al posto di un file del repository, senza seguire collegamenti.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::error::GitError;

/// Che cosa c'è in un percorso della cartella di lavoro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkFile {
    Missing,
    File {
        is_executable: bool,
    },
    /// Collegamento simbolico: conta dove porta, non ciò che c'è là.
    Link {
        target: PathBuf,
    },
    /// Cartella, per esempio un submodule o un altro repository. Su Windows anche una giunzione, altrove ciò che non è
    /// un file: aprendo una pipe si aspetterebbe per sempre.
    Folder,
    /// Una delle cartelle che lo contengono è in realtà un file o un collegamento, o quella con i dati di git, oppure lì
    /// c'è qualcosa che si chiama in un altro modo: ciò che si troverebbe non è quel file del progetto.
    Obstructed,
}

impl WorkFile {
    pub fn find(work_tree: &Path, path: &RepositoryPath) -> Self {
        if path.is_in_git_folder() {
            return Self::Obstructed;
        }
        let mut folder = work_tree.to_owned();
        // Su Windows anche `\\` separa le cartelle.
        let mut parts = path.as_str().split(std::path::is_separator).peekable();
        while let Some(part) = parts.next() {
            folder.push(part);
            let found = folder.symlink_metadata();
            if found.is_ok() && is_another_name(&folder, part) {
                return Self::Obstructed;
            }
            if parts.peek().is_none() {
                return found.map_or(Self::Missing, |found| Self::describe(&folder, &found));
            }
            match found {
                Err(_) => return Self::Missing,
                Ok(found) if found.is_dir() => {}
                Ok(_) => return Self::Obstructed,
            }
        }
        Self::Missing
    }

    fn describe(path: &Path, found: &std::fs::Metadata) -> Self {
        if found.is_symlink() {
            return match path.read_link() {
                Ok(target) if is_junction(found, &target) => Self::Folder,
                Ok(target) => Self::Link { target },
                Err(_) => Self::Missing,
            };
        }
        if !found.is_file() {
            return Self::Folder;
        }
        Self::File {
            is_executable: is_executable(found),
        }
    }
}

/// Vero se ciò che si trova in `place` non si chiama `name`: per i programmi più vecchi Windows dà un secondo nome a ogni
/// file, e con `GIT~2` si può arrivare in `.git`.
pub fn is_another_name(place: &Path, name: &str) -> bool {
    let is_listed_in = |folder: &Path| {
        let mut entries = folder.read_dir().into_iter().flatten().flatten();
        entries.any(|entry| folded(&entry.file_name().to_string_lossy()) == folded(name))
    };
    is_short(name) && !place.parent().is_some_and(is_listed_in)
}

/// Vero per un nome come quelli brevi di Windows, che chiama `GITHOO~1` una cartella `.githooks`.
pub fn is_short(name: &str) -> bool {
    let (base, extension) = name.split_once('.').unwrap_or((name, ""));
    let number = base.rsplit_once('~').map_or("", |(_, number)| number);
    let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    is_number && base.chars().count() <= 8 && extension.chars().count() <= 3
}

/// Vero se nel percorso non c'è nulla.
pub fn is_missing(repository: &RepositoryLayout, path: &RepositoryPath) -> bool {
    WorkFile::find(repository.root(), path) == WorkFile::Missing
}

/// Vero se nel percorso c'è un file o un collegamento, che si raggiunge senza seguirne altri: allora
/// appartiene al repository, e si può copiare o togliere.
pub fn is_work_file(repository: &RepositoryLayout, path: &RepositoryPath) -> bool {
    matches!(
        WorkFile::find(repository.root(), path),
        WorkFile::File { .. } | WorkFile::Link { .. }
    )
}

/// Falso se un altro programma tiene il file tutto per sé.
pub fn is_readable(repository: &RepositoryLayout, path: &RepositoryPath) -> bool {
    File::open(repository.root().join(path.as_str())).is_ok()
}

/// Vero per un altro repository che si trova in questo, registrato come submodule o no.
pub fn is_repository(work_tree: &Path, path: &RepositoryPath) -> bool {
    let is_folder = WorkFile::find(work_tree, path) == WorkFile::Folder;
    let git_folder = work_tree.join(path.as_str()).join(".git");
    is_folder && git_folder.symlink_metadata().is_ok()
}

/// Su Windows una giunzione porta sempre a una cartella, con il percorso completo: i file che ci si vedono
/// dentro sono altrove. Git non la registra, e per rifarla servirebbero altri strumenti: non si tocca.
#[cfg(windows)]
fn is_junction(found: &std::fs::Metadata, target: &Path) -> bool {
    use std::os::windows::fs::FileTypeExt;
    found.file_type().is_symlink_dir() && target.is_absolute()
}

#[cfg(not(windows))]
fn is_junction(_: &std::fs::Metadata, _: &Path) -> bool {
    false
}

/// Vero se sul disco c'è proprio questo nome, maiuscole comprese.
pub fn is_exact_name(work_tree: &Path, path: &RepositoryPath) -> bool {
    let mut folder = work_tree.to_owned();
    path.as_str().split('/').all(|part| {
        let entries = folder.read_dir();
        folder.push(part);
        entries.is_ok_and(|entries| entries.flatten().any(|entry| entry.file_name() == part))
    })
}

/// Vero dove di solito `README` e `readme` sono lo stesso file.
pub const IS_CASE_IGNORED: bool = cfg!(any(windows, target_os = "macos"));

/// Nome com'è per il sistema: su Windows e macOS di solito `README` e `readme` sono lo stesso file.
pub fn folded(name: &str) -> String {
    if IS_CASE_IGNORED {
        name.to_lowercase()
    } else {
        name.to_owned()
    }
}

/// Toglie un file o un collegamento, se c'è.
pub fn remove(path: &Path) -> io::Result<()> {
    #[cfg(feature = "faults")]
    crate::faults::before_writing()?;
    remove_one(path).or_else(|error| match error.kind() {
        io::ErrorKind::NotFound => Ok(()),
        _ => Err(error),
    })
}

/// Toglie un file o un collegamento che c'è.
pub fn remove_one(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        // Su Windows un collegamento a una cartella si toglie come una cartella.
        Err(_) if is_link(path) => std::fs::remove_dir(path),
        removed => removed,
    }
}

/// Una cartella vuota lascia il posto a un file. Falso se contiene qualcosa, o se è una giunzione: porta altrove, e
/// annullando non tornerebbe.
pub fn leave_place(folder: &Path) -> bool {
    !is_link(folder) && std::fs::remove_dir(folder).is_ok()
}

/// Toglie le cartelle rimaste vuote dopo aver tolto un file, come fa git, che non le conosce.
pub fn remove_empty_folders(root: &Path, file: &Path) {
    let folders = file.ancestors().skip(1);
    for folder in folders.take_while(|folder| *folder != root && folder.starts_with(root)) {
        // Una cartella con ancora qualcosa dentro non si elimina, e nemmeno quelle che la contengono.
        if std::fs::remove_dir(folder).is_err() {
            break;
        }
    }
}

/// La cartella di un file che si sta per scrivere.
pub fn make_folder_for(file: &Path) -> Result<(), GitError> {
    let folder = file.parent().unwrap_or(file);
    std::fs::create_dir_all(folder).map_err(|error| GitError::file(file, error))
}

pub fn is_link(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|found| found.is_symlink())
}

#[cfg(unix)]
pub fn link(target: &Path, path: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, path)
}

#[cfg(windows)]
pub fn link(target: &Path, path: &Path) -> io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    let folder = path.parent().unwrap_or(path);
    if folder.join(target).is_dir() {
        symlink_dir(target, path)
    } else {
        symlink_file(target, path)
    }
}

/// Permessi di un file appena creato, che ha già quelli scelti dall'utente per i file nuovi. Come fa git, uno
/// eseguibile lo può eseguire chi lo può leggere.
#[cfg(unix)]
pub fn set_permissions(file: &File, is_executable: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if !is_executable {
        return Ok(());
    }
    let mode = file.metadata()?.permissions().mode();
    let mode = mode | ((mode & 0o444) >> 2);
    file.set_permissions(std::fs::Permissions::from_mode(mode))
}

/// Su Windows non c'è nulla da impostare: la firma è quella che serve altrove.
#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps)]
pub fn set_permissions(_: &File, _: bool) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn is_executable(found: &std::fs::Metadata) -> bool {
    std::os::unix::fs::PermissionsExt::mode(&found.permissions()) & 0o100 != 0
}

/// Windows non ha questo permesso: di un file eseguibile lo ricorda solo git.
#[cfg(not(unix))]
fn is_executable(_: &std::fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests;
