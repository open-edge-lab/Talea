//! Un registro che nessuno sta più scrivendo: Talea si è chiusa prima di aver finito.

use std::fs::{File, TryLockError};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use talea_core::{RepositoryLayout, RepositoryPath};

use super::journal::{BESIDE, COPIED, FINISHED, FOLDER, IRREPLACEABLE, NEW, ROOT, write_line};
use super::{IGNORING, Returning, remove_moved_files};
use crate::discover::leads_to;

/// Un registro più lungo non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 64 * 1024 * 1024;

/// Per quanto resta ciò che non deve più tornare al suo posto. Quanto git tiene ciò che nessuno indica più.
const TIME_TO_LOOK_FOR_THEM: Duration = Duration::from_hours(14 * 24);

/// Un registro lasciato da chi non c'è più, prenotato da chi lo legge.
#[derive(Debug)]
pub(super) struct Abandoned {
    file: File,
    path: PathBuf,
    root: PathBuf,
    folder: PathBuf,
    has_beside: bool,
    /// Vero se il progetto da cui vengono i file è un altro, che li aspetta ancora: questo ne è una copia.
    is_of_a_copy: bool,
    pub return_to: Returning,
    pub is_finished: bool,
    /// File nuovi che possono essere rimasti accanto a quelli dell'utente.
    pub new: Vec<RepositoryPath>,
    /// File spostati, con il nome che hanno adesso.
    pub moved: Vec<(usize, RepositoryPath)>,
}

impl Abandoned {
    pub fn open(path: PathBuf) -> Option<Self> {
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
            is_of_a_copy: false,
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

    /// Lo stesso registro, se parla dei file di questa cartella di lavoro: con i posti dove si trovano adesso, perché il
    /// progetto può aver cambiato nome o posto.
    ///
    /// Lo dice il nome della cartella con i file, che è a caso: un repository preparato non lo può indovinare.
    pub fn found_in(mut self, repository: &RepositoryLayout) -> Option<Self> {
        let folder = repository.git_dir().join(self.folder.file_name()?);
        let is_there = folder.symlink_metadata().is_ok_and(|found| found.is_dir());
        // Più cartelle possono portare agli stessi dati di git: se quella di allora c'è ancora, i file sono suoi.
        let is_of_another = !is_same_place(&self.root, repository.root())
            && leads_to(&self.root, repository.git_dir());
        if !is_there || is_of_another {
            return None;
        }
        self.is_of_a_copy = self.folder.exists() && !is_same_place(&self.folder, &folder);
        self.folder = folder;
        repository.root().clone_into(&mut self.root);
        Some(self)
    }

    /// Vero se è passato molto tempo, e l'utente non ha nulla da ritrovare. Se i file non sono più dov'erano non lo si
    /// sa: il progetto può avere un altro nome, o stare su un disco staccato.
    pub fn is_forgotten(&self) -> bool {
        let written = self.file.metadata().and_then(|found| found.modified());
        let age = written.ok().and_then(|written| written.elapsed().ok());
        let must_be_found = match self.return_to {
            Returning::Elsewhere => false,
            Returning::ToTheirPlace => !self.is_finished,
            Returning::Irreplaceable => true,
        };
        age.is_some_and(|age| age > TIME_TO_LOOK_FOR_THEM) && !must_be_found && self.folder.exists()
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
        if self.is_of_a_copy {
            return Ok(());
        }
        write_line(&mut self.file, FINISHED, "")
    }

    /// Da chiamare quando l'utente non ha più nulla da ritrovare. Con ancora un file dentro resta tutto, perché il suo
    /// posto era di un altro: sparirà fra molto tempo.
    pub fn forget(self) {
        let is_empty = |folder: PathBuf| match folder.read_dir() {
            Ok(entries) => entries.flatten().all(|entry| entry.file_name() == IGNORING),
            Err(error) => error.kind() == io::ErrorKind::NotFound,
        };
        // Di una copia non si ricorderebbe più nessuno.
        if self.is_of_a_copy || self.folders().all(is_empty) {
            self.remove();
        }
    }

    /// Toglie i file, e poi il registro. Se qualcosa resta ci riproverà un'altra volta.
    pub fn remove(self) {
        let are_gone = self.folders().all(|folder| remove_moved_files(&folder));
        if are_gone && !self.is_of_a_copy {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn is_same_place(one: &Path, other: &Path) -> bool {
    match (one.canonicalize(), other.canonicalize()) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}
