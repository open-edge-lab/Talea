//! File di lavoro tolti dal loro posto un attimo prima di sostituirli.
//!
//! Fra il momento in cui si controlla un file e quello in cui git lo riscrive passano decine di millisecondi, e un editor può
//! salvarlo proprio allora. Spostandolo, invece, o la nuova versione è già lì dentro, e si nota, o arriverà come un file
//! nuovo, su cui git non scrive.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use talea_core::{RepositoryLayout, RepositoryPath};
use tempfile::{Builder, TempDir};

use crate::error::GitError;
use crate::stamps::{Stamps, read_stamp};
use crate::work_file::{self, is_work_file};

const PREFIX: &str = ".talea-moved-";

/// Per quanto resta ciò che non è potuto tornare al suo posto. Quanto git tiene ciò che nessuno indica più.
const TIME_TO_LOOK_FOR_THEM: Duration = Duration::from_hours(14 * 24);

/// Spariscono con questo valore, se prima non tornano al loro posto.
#[derive(Debug, Default)]
pub struct MovedFiles {
    /// Di solito una, fra i dati di git. Se quelli stanno su un altro disco, anche una accanto ai file.
    folders: Vec<TempDir>,
    files: Vec<MovedFile>,
}

#[derive(Debug)]
struct MovedFile {
    path: RepositoryPath,
    place: PathBuf,
    /// Dove si trova adesso.
    now: PathBuf,
}

impl MovedFiles {
    /// Sposta dei file. Quelli che non ci sono non contano. Se uno non si può spostare, per esempio perché un altro programma
    /// lo tiene aperto, si va avanti con gli altri. L'errore è il primo che si è incontrato.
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
            match self.move_away(repository, &place) {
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

    fn move_away(&mut self, repository: &RepositoryLayout, place: &Path) -> io::Result<PathBuf> {
        #[cfg(feature = "faults")]
        crate::faults::before_writing()?;
        let name = self.files.len().to_string();
        let mut moved = Err(ErrorKind::CrossesDevices.into());
        for (index, candidate) in [repository.git_dir(), repository.root()]
            .into_iter()
            .enumerate()
        {
            if index == self.folders.len() {
                remove_old_ones(candidate);
                let folder = Builder::new().prefix(PREFIX).tempdir_in(candidate)?;
                self.folders.push(folder);
            }
            let now = self.folders[index].path().join(&name);
            moved = std::fs::rename(place, &now).map(|()| now);
            if !matches!(&moved, Err(error) if error.kind() == ErrorKind::CrossesDevices) {
                break;
            }
        }
        moved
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
            // Meglio lasciarli lì che eliminarli.
            for folder in self.folders.drain(..) {
                let folder = folder.keep();
                tracing::error!(folder = %folder.display(), "some files of the user are still here");
            }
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
    let Ok(entries) = place.read_dir() else {
        return;
    };
    for entry in entries.flatten() {
        let is_ours = entry.file_name().to_string_lossy().starts_with(PREFIX);
        let is_old = || {
            let written = entry.metadata().and_then(|found| found.modified()).ok();
            let age = written.and_then(|written| written.elapsed().ok());
            age.is_some_and(|age| age > TIME_TO_LOOK_FOR_THEM)
        };
        if is_ours && is_old() {
            tracing::info!(folder = %entry.path().display(), "nobody looked for these files");
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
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

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    use talea_core::{RepositoryLayout, RepositoryPath};

    use super::{MovedFiles, TIME_TO_LOOK_FOR_THEM};
    use crate::stamps::Stamps;

    fn repository(root: &Path) -> RepositoryLayout {
        std::fs::create_dir(root.join(".git")).unwrap();
        RepositoryLayout::WorkTree {
            work_tree: root.to_owned(),
            git_dir: root.join(".git"),
            common_dir: root.join(".git"),
        }
    }

    #[test]
    fn a_file_saved_in_the_meantime_is_noticed_and_goes_back() {
        let folder = tempfile::tempdir().unwrap();
        let layout = repository(folder.path());
        let paths = ["a.txt", "deep/b.txt", "missing.txt"];
        let paths = paths.map(|name| RepositoryPath::parse(name).unwrap());
        std::fs::create_dir(folder.path().join("deep")).unwrap();
        let [a, b] = ["a.txt", "deep/b.txt"].map(|name| folder.path().join(name));
        for file in [&a, &b] {
            std::fs::write(file, "before").unwrap();
        }
        // Come quelli che Git LFS non lascia cambiare senza averli prenotati.
        let mut permissions = a.metadata().unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&a, permissions).unwrap();
        let seen = Stamps::of(&layout, &paths);
        for is_saved in [false, true] {
            if is_saved {
                std::fs::write(&b, "saved now").unwrap();
            }
            let mut moved = MovedFiles::default();
            moved.take(&layout, &paths).unwrap();
            moved.remove_empty_folders(folder.path());
            assert!(!a.exists() && !b.parent().unwrap().exists());
            assert_eq!(moved.are_as_seen(&seen), !is_saved);
            moved.put_back();
        }
        assert!(a.metadata().unwrap().permissions().readonly());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "before");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "saved now");
        let mut moved = MovedFiles::default();
        moved.take(&layout, &paths).unwrap();
        drop(moved);
        assert!(!a.exists() && !b.exists());
        let left = std::fs::read_dir(folder.path().join(".git")).unwrap();
        assert_eq!(left.count(), 0);
    }

    #[test]
    fn what_was_left_behind_goes_away_after_a_while() {
        let folder = tempfile::tempdir().unwrap();
        let layout = repository(folder.path());
        let path = RepositoryPath::parse("a.txt").unwrap();
        let left = |name: &str, age: Duration| {
            let left = folder.path().join(".git").join(name);
            std::fs::create_dir(&left).unwrap();
            set_age(&left, age);
            left
        };
        let old = left(
            ".talea-moved-old",
            TIME_TO_LOOK_FOR_THEM + Duration::from_hours(1),
        );
        let recent = left(".talea-moved-recent", Duration::from_hours(1));
        let other = left("other", TIME_TO_LOOK_FOR_THEM + Duration::from_hours(1));
        std::fs::write(folder.path().join("a.txt"), "before").unwrap();
        MovedFiles::default().take(&layout, [&path]).unwrap();
        assert!(!old.exists());
        assert!(recent.exists() && other.exists());
    }

    #[cfg(unix)]
    fn set_age(folder: &Path, age: Duration) {
        let folder = std::fs::File::open(folder).unwrap();
        folder.set_modified(SystemTime::now() - age).unwrap();
    }

    #[cfg(windows)]
    fn set_age(folder: &Path, age: Duration) {
        use std::os::windows::fs::OpenOptionsExt;
        // Senza chiedere questo una cartella non si apre.
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        let mut options = std::fs::File::options();
        let options = options.write(true).custom_flags(BACKUP_SEMANTICS);
        let folder = options.open(folder).unwrap();
        folder.set_modified(SystemTime::now() - age).unwrap();
    }

    #[test]
    fn only_the_newer_ones_go_back() {
        let folder = tempfile::tempdir().unwrap();
        let layout = repository(folder.path());
        let paths = ["a.txt", "b.txt"].map(|name| RepositoryPath::parse(name).unwrap());
        let [a, b] = ["a.txt", "b.txt"].map(|name| folder.path().join(name));
        for file in [&a, &b] {
            std::fs::write(file, "before").unwrap();
        }
        let seen = Stamps::of(&layout, &paths);
        std::fs::write(&b, "saved now").unwrap();
        let mut moved = MovedFiles::default();
        moved.take(&layout, &paths).unwrap();
        moved.put_newer_back(&seen);
        drop(moved);
        assert!(!a.exists());
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "saved now");
    }

    #[test]
    fn a_newer_file_is_not_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let layout = repository(folder.path());
        let path = RepositoryPath::parse("a.txt").unwrap();
        let file = folder.path().join("a.txt");
        std::fs::write(&file, "before").unwrap();
        let mut moved = MovedFiles::default();
        moved.take(&layout, [&path]).unwrap();
        std::fs::write(&file, "newer").unwrap();
        moved.put_back();
        drop(moved);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "newer");
        // Quello di prima si ritrova.
        let kept = std::fs::read_dir(folder.path().join(".git")).unwrap();
        assert_eq!(kept.count(), 1);
    }
}
