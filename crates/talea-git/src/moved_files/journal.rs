//! Dove si segna quali file si stanno spostando, per rimetterli al loro posto se Talea si chiude prima di aver finito.
//!
//! Sta fra i dati di Talea, mai nel repository: ciò che si trova lì dentro può averlo preparato chiunque, e riaprendolo
//! Talea scriverebbe dei file scelti da lui.

use std::fs::{File, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use talea_core::{RepositoryLayout, RepositoryPath};
use tempfile::Builder;

use super::{Returning, is_older, remove_moved_files};

/// Un registro più lungo non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 64 * 1024 * 1024;

/// La cartella dei registri. Senza, i file rimasti a metà quando Talea si chiude non tornano da soli.
#[derive(Debug, Clone, Default)]
pub struct Journal(Option<Arc<Path>>);

impl Journal {
    pub fn in_folder(folder: &Path) -> Self {
        Self(Some(folder.into()))
    }

    /// Comincia un registro, prima di spostare dei file in `folder`. Niente se non c'è dove tenerlo.
    pub(super) fn begin(
        &self,
        repository: &RepositoryLayout,
        folder: &Path,
        return_to: Returning,
    ) -> io::Result<Option<Record>> {
        let Some(journal) = &self.0 else {
            return Ok(None);
        };
        std::fs::create_dir_all(journal)?;
        self.remove_old_ones();
        let started = Builder::new()
            .disable_cleanup(true)
            .make_in(journal, |path| File::create_new(path))?;
        let path = started.path().to_owned();
        let file = started.into_file();
        if let Err(error) = file.lock() {
            // Succede su qualche disco in rete. Nemmeno chi li cerca potrà prenotarlo, e li lascerà lì.
            tracing::warn!(%error, "the record of the moved files is not locked");
        }
        let mut record = Record {
            file,
            path,
            is_kept: false,
        };
        for (what, place) in [(ROOT, repository.root()), (FOLDER, folder)] {
            let place = place.to_str().ok_or(io::ErrorKind::InvalidFilename)?;
            record.write(what, place)?;
        }
        match return_to {
            Returning::Elsewhere => record.write(COPIED, "")?,
            Returning::ToTheirPlace => {}
            Returning::Irreplaceable => record.write(IRREPLACEABLE, "")?,
        }
        Ok(Some(record))
    }

    /// I registri che nessuno sta scrivendo: chi li aveva cominciati non c'è più.
    pub(super) fn abandoned(&self) -> impl Iterator<Item = Abandoned> {
        let entries = self.0.iter().filter_map(|journal| journal.read_dir().ok());
        let files = entries.flatten().flatten().filter(|entry| {
            let kind = entry.file_type();
            kind.is_ok_and(|kind| kind.is_file())
        });
        files.filter_map(|entry| Abandoned::open(entry.path()))
    }

    /// Dimentica i file che nessuno ha cercato per molto tempo.
    fn remove_old_ones(&self) {
        for record in self.abandoned() {
            if is_older(&record.path) {
                tracing::info!(folder = %record.folder.display(), "nobody looked for these files");
                record.remove();
            }
        }
    }
}

// Ciò che dice un registro: ogni riga è una di queste parole, o il numero di un file spostato, seguita da un percorso.

/// Cartella di lavoro da cui vengono i file.
const ROOT: &str = "root";
/// Dove si trovano adesso.
const FOLDER: &str = "folder";
/// Alcuni sono in una cartella con lo stesso nome, ma fra i file del progetto.
const BESIDE: &str = "beside";
/// Un file nuovo, che per un attimo sta accanto a quelli dell'utente.
const NEW: &str = "new";
/// L'utente ne ritrova da sé una copia: non devono tornare.
const COPIED: &str = "copied";
/// Quelli che non possono tornare non sono in nessun altro posto.
const IRREPLACEABLE: &str = "irreplaceable";
/// Il cambiamento per cui si erano spostati è riuscito: non devono più tornare.
const FINISHED: &str = "finished";

/// Finché esiste è prenotato. Sparisce con questo valore, dopo i file di cui parla.
#[derive(Debug)]
pub(super) struct Record {
    file: File,
    path: PathBuf,
    is_kept: bool,
}

impl Record {
    /// Da chiamare prima di spostare un file: `number` è il nome che prenderà.
    pub fn add(&mut self, number: usize, path: &RepositoryPath) -> io::Result<()> {
        self.write(&number.to_string(), path.as_str())
    }

    /// Da chiamare prima di creare un file nuovo, che per un attimo sta accanto a quelli dell'utente.
    pub fn announce(&mut self, path: &str) -> io::Result<()> {
        self.write(NEW, path.trim_start_matches('/'))
    }

    /// Da chiamare prima di creare una seconda cartella, fra i file del progetto.
    pub fn announce_beside(&mut self) -> io::Result<()> {
        self.write(BESIDE, "")
    }

    pub fn finish(&mut self) -> io::Result<()> {
        self.write(FINISHED, "")
    }

    /// I file restano dove sono, e questo registro con loro.
    pub fn keep(&mut self) {
        self.is_kept = true;
    }

    fn write(&mut self, what: &str, path: &str) -> io::Result<()> {
        write_line(&mut self.file, what, path)
    }
}

impl Drop for Record {
    fn drop(&mut self) {
        if !self.is_kept
            && let Err(error) = std::fs::remove_file(&self.path)
        {
            tracing::warn!(%error, record = %self.path.display(), "the record of the moved files is still there");
        }
    }
}

fn write_line(file: &mut File, what: &str, path: &str) -> io::Result<()> {
    file.write_all(format!("{what}\0{path}\0").as_bytes())
}

/// Un registro lasciato da chi non c'è più, prenotato da chi lo legge.
#[derive(Debug)]
pub(super) struct Abandoned {
    file: File,
    path: PathBuf,
    pub root: PathBuf,
    pub folder: PathBuf,
    has_beside: bool,
    pub return_to: Returning,
    pub is_finished: bool,
    /// File nuovi che possono essere rimasti accanto a quelli dell'utente.
    pub new: Vec<RepositoryPath>,
    /// File spostati, con il nome che hanno adesso.
    pub moved: Vec<(usize, RepositoryPath)>,
}

impl Abandoned {
    fn open(path: PathBuf) -> Option<Self> {
        let mut file = File::options().read(true).write(true).open(&path).ok()?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return None,
            Err(TryLockError::Error(error)) => {
                tracing::warn!(%error, record = %path.display(), "moved files were left there");
                return None;
            }
        }
        let mut text = String::new();
        let read = (&mut file).take(LONGEST_BYTES).read_to_string(&mut text);
        if let Err(error) = read {
            tracing::warn!(%error, record = %path.display(), "a record of moved files is not readable");
            return None;
        }
        Self::parse(file, path, &text)
    }

    /// Le ultime parole possono mancare: Talea si è chiusa mentre le scriveva.
    fn parse(file: File, path: PathBuf, text: &str) -> Option<Self> {
        let mut found = Self {
            file,
            path,
            root: PathBuf::new(),
            folder: PathBuf::new(),
            has_beside: false,
            return_to: Returning::ToTheirPlace,
            is_finished: false,
            new: Vec::new(),
            moved: Vec::new(),
        };
        let mut fields = text.split('\0');
        while let (Some(what), Some(place)) = (fields.next(), fields.next()) {
            match what {
                ROOT => found.root = place.into(),
                FOLDER => found.folder = place.into(),
                BESIDE => found.has_beside = true,
                COPIED => found.return_to = Returning::Elsewhere,
                IRREPLACEABLE => found.return_to = Returning::Irreplaceable,
                FINISHED => found.is_finished = true,
                NEW => found.new.extend(RepositoryPath::parse(place)),
                number => {
                    let number = number.parse().ok();
                    found.moved.extend(number.zip(RepositoryPath::parse(place)));
                }
            }
        }
        let is_known = !found.root.as_os_str().is_empty() && !found.folder.as_os_str().is_empty();
        is_known.then_some(found)
    }

    /// Dove possono trovarsi i file, dalla prima cartella in cui li si mette.
    pub fn folders(&self) -> impl Iterator<Item = PathBuf> {
        let name = self.folder.file_name().filter(|_| self.has_beside);
        let beside = name.map(|name| self.root.join(name));
        [self.folder.clone()].into_iter().chain(beside)
    }

    /// Da qui in poi quelli che restano non tornano più da soli.
    pub fn finish(&mut self) -> io::Result<()> {
        self.is_finished = true;
        write_line(&mut self.file, FINISHED, "")
    }

    /// Toglie i file, e poi il registro. Se qualcosa resta ci riproverà un'altra volta.
    pub fn remove(self) {
        let are_gone = self.folders().all(|folder| remove_moved_files(&folder));
        if are_gone {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}
