//! Dove si segna quali file si stanno spostando, per rimetterli al loro posto se Talea si chiude prima di aver finito.
//!
//! Sta fra i dati di Talea, mai nel repository: ciò che si trova lì dentro può averlo preparato chiunque, e riaprendolo
//! Talea scriverebbe dei file scelti da lui.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use talea_core::{RepositoryLayout, RepositoryPath};
use tempfile::Builder;

use super::Returning;
use super::abandoned::Abandoned;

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
        self.remove_old_ones();
        // Chi legge l'errore deve sapere che non è la cartella del progetto.
        let explain = |error: io::Error| {
            let reason = format!(
                "the record cannot be kept in {}: {error}",
                journal.display()
            );
            io::Error::new(error.kind(), reason)
        };
        std::fs::create_dir_all(journal).map_err(explain)?;
        let started = Builder::new()
            .disable_cleanup(true)
            .make_in(journal, |path| File::create_new(path))
            .map_err(explain)?;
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

    /// Toglie i file che nessuno ha cercato per molto tempo, anche negli altri repository. Quelli che l'utente deve
    /// ancora ritrovare restano, per quanto tempo passi.
    fn remove_old_ones(&self) {
        for record in self.abandoned() {
            if record.is_forgotten() {
                tracing::info!(record = %record.path().display(), "nobody looked for these files");
                record.remove();
            }
        }
    }
}

// Ciò che dice un registro: ogni riga è una di queste parole, o il numero di un file spostato, seguita da un percorso.

/// Cartella di lavoro da cui vengono i file.
pub(super) const ROOT: &str = "root";
/// Dove si trovano adesso.
pub(super) const FOLDER: &str = "folder";
/// Alcuni sono in una cartella con lo stesso nome, ma fra i file del progetto.
pub(super) const BESIDE: &str = "beside";
/// Un file nuovo, che per un attimo sta accanto a quelli dell'utente.
pub(super) const NEW: &str = "new";
/// L'utente ne ritrova da sé una copia: non devono tornare.
pub(super) const COPIED: &str = "copied";
/// Quelli che non possono tornare non sono in nessun altro posto.
pub(super) const IRREPLACEABLE: &str = "irreplaceable";
/// Il cambiamento per cui si erano spostati è riuscito: non devono più tornare.
pub(super) const FINISHED: &str = "finished";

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

pub(super) fn write_line(file: &mut File, what: &str, path: &str) -> io::Result<()> {
    file.write_all(format!("{what}\0{path}\0").as_bytes())
}
