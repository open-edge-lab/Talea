//! Da dove vengono i file spostati, per rimetterli al loro posto se Talea si chiude prima di aver finito.

use std::fs::{File, TryLockError};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use talea_core::{RepositoryLayout, RepositoryPath};

use super::{IGNORING, our_folders, put_back_one};
use crate::error::GitError;
use crate::replacing::is_unfinished;
use crate::work_file::{is_missing, is_work_file, make_folder_for};

/// Accanto ai file spostati, che si chiamano con un numero.
const NAME: &str = "places";

/// Al posto del numero, per un file nuovo che sta accanto a quelli dell'utente.
const NEW: &str = "new";

/// Al posto del numero, e senza un percorso: quelli che non possono tornare non sono in nessun altro posto.
const IRREPLACEABLE: &str = "irreplaceable";

/// Come sopra: il cambiamento per cui si erano spostati è riuscito.
const FINISHED: &str = "finished";

/// Finché esiste è prenotato: chi lo trova libero sa che chi lo scriveva non c'è più.
#[derive(Debug)]
pub struct Record(File);

impl Record {
    pub fn create(folder: &Path, is_irreplaceable: bool) -> io::Result<Self> {
        let file = File::create_new(folder.join(NAME))?;
        if let Err(error) = file.lock() {
            // Succede su qualche disco in rete. Nemmeno chi li cerca potrà prenotarlo, e li lascerà lì.
            tracing::warn!(%error, "the record of the moved files is not locked");
        }
        let mut record = Self(file);
        if is_irreplaceable {
            record.write(IRREPLACEABLE, "")?;
        }
        Ok(record)
    }

    pub fn finish(&mut self) -> io::Result<()> {
        self.write(FINISHED, "")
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

/// Un file dell'utente che non è potuto tornare al suo posto, e che non è in nessun altro.
#[derive(Debug)]
pub struct LeftAside {
    path: RepositoryPath,
    /// Dove si trova adesso.
    now: PathBuf,
}

impl LeftAside {
    /// Dove si trovava.
    pub fn path(&self) -> &RepositoryPath {
        &self.path
    }

    /// Lo porta in un posto libero.
    pub fn move_to(&self, place: &Path) -> Result<(), GitError> {
        make_folder_for(place)?;
        std::fs::rename(&self.now, place).map_err(|error| GitError::file(place, error))?;
        if let Some(folder) = self.now.parent() {
            remove_if_empty(folder);
        }
        Ok(())
    }
}

/// Rimette al loro posto i file che Talea stava sostituendo quando è stata chiusa, e toglie quelli che non aveva finito
/// di scrivere. Dove intanto c'è altro, resta quello: la risposta dice quali non sono in nessun altro posto.
///
/// Non tocca quelli di un'altra Talea che sta ancora lavorando. Fra loro può esserci un hook: va chiamata prima di
/// guardare quali programmi possono partire.
#[must_use]
pub fn return_moved_files(repository: &RepositoryLayout) -> Vec<LeftAside> {
    let RepositoryLayout::WorkTree {
        work_tree, git_dir, ..
    } = repository
    else {
        return Vec::new();
    };
    let folders = [git_dir, work_tree]
        .into_iter()
        .flat_map(|place| our_folders(place));
    let left = folders.flat_map(|folder| {
        return_from(repository, &folder).unwrap_or_else(|error| {
            tracing::warn!(%error, folder = %folder.display(), "moved files were left there");
            Vec::new()
        })
    });
    left.collect()
}

fn return_from(repository: &RepositoryLayout, folder: &Path) -> io::Result<Vec<LeftAside>> {
    let record = folder.join(NAME);
    let mut file = match File::options().read(true).write(true).open(&record) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        opened => opened?,
    };
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => return Ok(Vec::new()),
        Err(TryLockError::Error(error)) => return Err(error),
        Ok(()) => {}
    }
    let mut places = String::new();
    file.read_to_string(&mut places)?;
    let mut fields = places.split_terminator('\0');
    let mut entries = Vec::new();
    while let (Some(now), Some(path)) = (fields.next(), fields.next()) {
        entries.push((now, path));
    }
    let says = |what: &str| entries.iter().any(|(now, _)| *now == what);
    let (is_irreplaceable, is_finished) = (says(IRREPLACEABLE), says(FINISHED));
    let (mut count, mut left, mut outcome) = (0, Vec::new(), Ok(()));
    for (now, path) in entries {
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
        if !now.symlink_metadata().is_ok_and(|found| !found.is_dir()) {
            continue;
        }
        if !is_finished && is_missing(repository, &path) {
            match put_back_one(&now, &repository.root().join(path.as_str())) {
                Ok(()) => count += 1,
                Err(error) => outcome = outcome.and(Err(error)),
            }
        } else if is_irreplaceable {
            left.push(LeftAside { path, now });
        }
    }
    drop(file);
    if count > 0 {
        tracing::warn!(count, folder = %folder.display(), "files went back to their place");
    }
    // Se non ci è riuscito ci riproverà.
    outcome?;
    std::fs::remove_file(record)?;
    remove_if_empty(folder);
    Ok(left)
}

/// Con ancora qualcosa dentro resta: il posto era di un altro file.
fn remove_if_empty(folder: &Path) {
    let entries = folder.read_dir().into_iter().flatten().flatten();
    let names: Vec<_> = entries.map(|entry| entry.file_name()).collect();
    if names.iter().all(|name| name == IGNORING) {
        // Se non ci riesce sparirà con quelle vecchie.
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[cfg(test)]
mod tests;
