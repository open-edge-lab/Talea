//! Da dove vengono i file spostati, per rimetterli al loro posto se Talea si chiude prima di aver finito.

use std::fs::{File, TryLockError};
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;

use talea_core::{RepositoryLayout, RepositoryPath};

use super::{our_folders, put_back_one};
use crate::replacing::is_unfinished;
use crate::work_file::{is_missing, is_work_file};

/// Accanto ai file spostati, che si chiamano con un numero.
const NAME: &str = "places";

/// Al posto del numero, per un file nuovo che sta accanto a quelli dell'utente.
const NEW: &str = "new";

/// Finché esiste è prenotato: chi lo trova libero sa che chi lo scriveva non c'è più.
#[derive(Debug)]
pub struct Record(File);

impl Record {
    pub fn create(folder: &Path) -> io::Result<Self> {
        let file = File::create_new(folder.join(NAME))?;
        if let Err(error) = file.lock() {
            // Succede su qualche disco in rete. Nemmeno chi li cerca potrà prenotarlo, e li lascerà lì.
            tracing::warn!(%error, "the record of the moved files is not locked");
        }
        Ok(Self(file))
    }

    /// Da chiamare prima di spostare un file: `now` è il numero che prenderà.
    pub fn add(&mut self, now: usize, path: &RepositoryPath) -> io::Result<()> {
        self.write(&now.to_string(), path.as_str())
    }

    /// Da chiamare prima di creare un file nuovo, che per un attimo sta accanto a quelli dell'utente.
    pub fn announce(&mut self, path: &str) -> io::Result<()> {
        self.write(NEW, path.trim_start_matches('/'))
    }

    fn write(&mut self, what: &str, path: &str) -> io::Result<()> {
        self.0.write_all(format!("{what}\0{path}\0").as_bytes())
    }
}

/// Rimette al loro posto i file che Talea stava sostituendo quando è stata chiusa, e toglie quelli che non aveva finito
/// di scrivere. Dove intanto c'è altro, resta quello.
///
/// Non tocca quelli di un'altra Talea che sta ancora lavorando. Fra loro può esserci un hook: va chiamata prima di
/// guardare quali programmi possono partire.
pub fn return_moved_files(repository: &RepositoryLayout) {
    let RepositoryLayout::WorkTree {
        work_tree, git_dir, ..
    } = repository
    else {
        return;
    };
    for place in [git_dir, work_tree] {
        for folder in our_folders(place) {
            match return_from(repository, &folder) {
                Ok(0) => {}
                Ok(count) => {
                    tracing::warn!(count, folder = %folder.display(), "files went back to their place");
                }
                Err(error) => {
                    tracing::warn!(%error, folder = %folder.display(), "moved files were left there");
                }
            }
        }
    }
}

/// Risponde quanti ne ha rimessi a posto.
fn return_from(repository: &RepositoryLayout, folder: &Path) -> io::Result<usize> {
    let record = folder.join(NAME);
    let mut file = match File::options().read(true).write(true).open(&record) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
        opened => opened?,
    };
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => return Ok(0),
        Err(TryLockError::Error(error)) => return Err(error),
        Ok(()) => {}
    }
    let mut places = String::new();
    file.read_to_string(&mut places)?;
    let mut fields = places.split_terminator('\0');
    let (mut count, mut outcome) = (0, Ok(()));
    while let (Some(now), Some(path)) = (fields.next(), fields.next()) {
        // Può averlo scritto chi ha preparato il repository: da qui non si esce, né leggendo né scrivendo. Fra i dati
        // di git invece, dove si trova questo registro, poteva già mettere ciò che voleva.
        let Some(path) = RepositoryPath::parse(path) else {
            continue;
        };
        if now == NEW {
            if is_unfinished(path.as_str()) && is_work_file(repository, &path) {
                let removed = std::fs::remove_file(repository.root().join(path.as_str()));
                outcome = outcome.and(removed);
            }
            continue;
        }
        let Ok(now) = now.parse::<usize>() else {
            continue;
        };
        let now = folder.join(now.to_string());
        let is_file = now.symlink_metadata().is_ok_and(|found| !found.is_dir());
        if is_file && is_missing(repository, &path) {
            match put_back_one(&now, &repository.root().join(path.as_str())) {
                Ok(()) => count += 1,
                Err(error) => outcome = outcome.and(Err(error)),
            }
        }
    }
    drop(file);
    // Se non ci è riuscito ci riproverà.
    outcome?;
    std::fs::remove_file(record)?;
    // Con ancora qualcosa dentro non si elimina: il posto era di un altro file.
    let _ = std::fs::remove_dir(folder);
    Ok(count)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use talea_core::{RepositoryLayout, RepositoryPath};

    use super::super::MovedFiles;
    use super::super::tests::repository;
    use super::{NAME, return_moved_files};

    fn folders(root: &Path) -> Vec<PathBuf> {
        let entries = std::fs::read_dir(root.join(".git")).unwrap();
        entries.map(|entry| entry.unwrap().path()).collect()
    }

    /// Sposta `a.txt` e `deep/b.txt`, e si interrompe.
    fn interrupted(layout: &RepositoryLayout) {
        let paths = ["a.txt", "deep/b.txt"].map(|name| RepositoryPath::parse(name).unwrap());
        let layout = layout.clone();
        let interrupted = std::thread::spawn(move || {
            let mut moved = MovedFiles::recorded();
            moved.take(&layout, &paths).unwrap();
            moved.remove_empty_folders(layout.root());
            // Finché chi li ha spostati lavora, nessun altro li tocca.
            return_moved_files(&layout);
            assert!(!layout.root().join("a.txt").exists());
            std::panic::resume_unwind(Box::new("closed"));
        });
        interrupted.join().unwrap_err();
    }

    /// Fuori da Windows un processo che un'altra prova sta avviando tiene prenotato anche questo registro, finché non è
    /// partito davvero.
    fn return_when_free(layout: &RepositoryLayout, awaited: &Path) {
        let start = Instant::now();
        loop {
            return_moved_files(layout);
            if awaited.exists() || start.elapsed() > Duration::from_secs(5) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn files_go_back_if_who_moved_them_is_gone() {
        let folder = tempfile::tempdir().unwrap();
        let layout = repository(folder.path());
        std::fs::create_dir(folder.path().join("deep")).unwrap();
        let [a, b] = ["a.txt", "deep/b.txt"].map(|name| folder.path().join(name));
        for file in [&a, &b] {
            std::fs::write(file, "mine").unwrap();
        }
        interrupted(&layout);
        assert!(!a.exists() && !b.parent().unwrap().exists());
        return_when_free(&layout, &b);
        for file in [&a, &b] {
            assert_eq!(std::fs::read_to_string(file).unwrap(), "mine");
        }
        assert_eq!(folders(folder.path()).len(), 0);
        // Se al loro posto intanto c'è altro resta quello, e l'altro non si butta. Dopo non se ne parla più.
        interrupted(&layout);
        std::fs::write(&a, "newer").unwrap();
        return_when_free(&layout, &b);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "newer");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "mine");
        let left = folders(folder.path());
        assert_eq!(std::fs::read_to_string(left[0].join("0")).unwrap(), "mine");
        std::fs::remove_file(&a).unwrap();
        return_moved_files(&layout);
        assert!(!a.exists());
    }

    /// `git add` lo prenderebbe per un file nuovo dell'utente.
    #[test]
    fn a_file_that_was_not_finished_goes_away() {
        let folder = tempfile::tempdir().unwrap();
        let layout = repository(folder.path());
        std::fs::create_dir(folder.path().join("deep")).unwrap();
        for name in ["a.txt", "deep/b.txt"] {
            let path = RepositoryPath::parse(name).unwrap();
            let interrupted = {
                let layout = layout.clone();
                std::thread::spawn(move || {
                    let mut moved = MovedFiles::recorded();
                    let near = moved.create_beside(&layout, &path).unwrap();
                    let near = near.into_temp_path().keep().unwrap();
                    assert!(near.exists());
                    // Resta la cartella, con il suo registro.
                    let place = layout.root().join(path.as_str());
                    std::fs::write(&place, "mine").unwrap();
                    moved.take(&layout, [&path]).unwrap();
                    std::panic::resume_unwind(Box::new("closed"));
                })
            };
            interrupted.join().unwrap_err();
            let place = folder.path().join(name);
            return_when_free(&layout, &place);
            let beside = std::fs::read_dir(place.parent().unwrap()).unwrap();
            let beside = beside.map(|entry| entry.unwrap().file_name());
            let ours = beside.filter(|name| name.to_string_lossy().starts_with(".talea-"));
            assert_eq!(ours.count(), 0, "{name}");
        }
    }

    /// Un repository scaricato può contenere una cartella con lo stesso nome, preparata da qualcun altro.
    #[test]
    fn a_forged_record_does_not_lead_elsewhere() {
        let outside = tempfile::tempdir().unwrap();
        let root = outside.path().join("repository");
        std::fs::create_dir(&root).unwrap();
        let layout = repository(&root);
        let forged = root.join(".git/.talea-moved-forged");
        std::fs::create_dir(&forged).unwrap();
        for (now, content) in [("0", "zero"), ("1", "one")] {
            std::fs::write(forged.join(now), content).unwrap();
        }
        std::fs::create_dir(forged.join("2")).unwrap();
        std::fs::write(outside.path().join("secret"), "secret").unwrap();
        let records = [
            ("0", "../escaped"),
            ("../../../secret", "secret"),
            ("2", "folder"),
            ("1", "fine.txt"),
            // Si toglie solo ciò che ha il nome dei file non finiti.
            ("new", "../secret"),
            ("new", "mine.txt"),
        ];
        std::fs::write(root.join("mine.txt"), "mine").unwrap();
        let records = records.map(|(now, path)| format!("{now}\0{path}\0"));
        std::fs::write(forged.join(NAME), records.concat() + "1\0cut").unwrap();
        return_moved_files(&layout);
        let mut names: Vec<_> = std::fs::read_dir(&root).unwrap().collect();
        names.retain(|entry| entry.as_ref().unwrap().file_name() != ".git");
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(root.join("mine.txt").exists());
        assert_eq!(
            std::fs::read_to_string(root.join("fine.txt")).unwrap(),
            "one"
        );
        assert!(!outside.path().join("escaped").exists());
        assert!(outside.path().join("secret").exists());
    }
}
