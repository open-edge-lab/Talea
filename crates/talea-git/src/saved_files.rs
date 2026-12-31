//! Copie esatte di file di lavoro, tenute fra gli oggetti di git.
//!
//! `git stash` non basta: può cambiare i fine riga, e non funziona senza commit o con dei conflitti. Qui
//! si conservano i byte, senza passare dai filtri. Git elimina gli oggetti che nessuno usa solo dopo due
//! settimane, molto più di quanto dura Annulla.

mod batch;
mod copies;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

use self::batch::BatchWriter;
use crate::error::GitError;
use crate::hashing::{Purpose, hash_files};
use crate::new_file::NewFile;
use crate::object_id::ObjectId;
use crate::replacing;
use crate::runner::{ChangingGit, Git};
use crate::stamps::{Stamp, Stamps};
use crate::work_file::{
    self, WorkFile, folded, is_exact_name, is_readable, leave_place, make_folder_for,
};

/// Alcuni file di lavoro com'erano in un certo momento, compresi quelli che mancavano.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedFiles(BTreeMap<RepositoryPath, Content>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Content {
    /// Non c'è nessun file: può esserci una cartella, o un file al posto di una sua cartella.
    Absent,
    File {
        object: ObjectId,
        is_executable: bool,
    },
    Link {
        target: PathBuf,
    },
    /// Un altro programma non lo lascia leggere: non si può confrontare.
    Unreadable,
}

impl SavedFiles {
    /// Copia i file come sono adesso.
    pub async fn read(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        files: &ChosenFiles,
        purpose: Purpose,
    ) -> Result<Self, GitError> {
        let paths: Vec<_> = files.iter().cloned().collect();
        Self::read_all(git, repository, paths, purpose).await
    }

    /// File che non sono come in nessuno dei due momenti.
    pub fn unlike(&self, one: &Self, other: &Self) -> Vec<RepositoryPath> {
        let files = self.0.iter();
        let unlike = files.filter(|(path, content)| {
            let mut moments = [one, other].into_iter();
            !moments.any(|moment| moment.0.get(path) == Some(content))
        });
        unlike.map(|(path, _)| path.clone()).collect()
    }

    /// Dei soli file indicati.
    #[must_use]
    pub fn only<'a>(&self, chosen: impl IntoIterator<Item = &'a RepositoryPath>) -> Self {
        let chosen = chosen.into_iter();
        let known = chosen.filter_map(|path| self.0.get_key_value(path));
        Self(
            known
                .map(|(path, content)| (path.clone(), content.clone()))
                .collect(),
        )
    }

    /// Per i file che ci sono anche in una copia più recente, vale quella.
    pub fn update(&mut self, newer: Self) {
        self.0.extend(newer.0);
    }

    /// File che in un altro momento hanno un contenuto diverso, o non ci sono.
    pub fn changed_in(&self, other: &Self) -> Vec<RepositoryPath> {
        let changed = self.0.iter();
        let changed = changed.filter(|(path, content)| other.0.get(path) != Some(content));
        changed.map(|(path, _)| path.clone()).collect()
    }

    async fn read_all(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        paths: Vec<RepositoryPath>,
        purpose: Purpose,
    ) -> Result<Self, GitError> {
        let work_tree = work_tree(repository)?;
        // Se serve una copia, un file che non si legge è un errore. Se no gli altri si confrontano lo stesso.
        let is_unreadable = |file: &WorkFile, path: &RepositoryPath| {
            purpose == Purpose::Recognise
                && matches!(file, WorkFile::File { .. })
                && !is_readable(repository, path)
        };
        let found = find_all(work_tree, paths).into_iter();
        let found = found.map(|(file, path)| (is_unreadable(&file, &path), file, path));
        let found: Vec<_> = found.collect();
        let regular = found.iter().filter(|(is_unreadable, file, _)| {
            !is_unreadable && matches!(file, WorkFile::File { .. })
        });
        let names: Vec<_> = regular.map(|(_, _, path)| path.to_string()).collect();
        let objects = hash_files(git.reader(), repository, &names, purpose).await?;
        let mut objects = objects.into_iter();
        let saved = found.into_iter().map(|(is_unreadable, file, path)| {
            let content = match file {
                _ if is_unreadable => Content::Unreadable,
                WorkFile::Missing | WorkFile::Folder | WorkFile::Obstructed => Content::Absent,
                WorkFile::Link { target } => Content::Link { target },
                WorkFile::File { is_executable } => Content::File {
                    object: objects.next()?,
                    is_executable,
                },
            };
            Some((path, content))
        });
        let saved: Option<BTreeMap<_, _>> = saved.collect();
        saved.map(Self).ok_or_else(|| GitError::InvalidOutput {
            command: "hash-object",
            reason: "some files have no identifier".to_owned(),
        })
    }

    /// Un file com'era, pronto a tornare al suo posto.
    pub async fn new_file(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
    ) -> Result<NewFile, GitError> {
        match self.0.get(path) {
            Some(Content::Absent) => Ok(NewFile::Missing),
            Some(Content::Link { target }) => Ok(NewFile::Link(target.clone())),
            Some(Content::File {
                object,
                is_executable,
            }) => NewFile::copy_of(git.reader(), repository, *object, *is_executable).await,
            Some(Content::Unreadable) | None => {
                let reason = format!("there is no copy of {path}");
                Err(GitError::Outdated { reason })
            }
        }
    }

    /// Riscrive i file com'erano, solo dove sono diversi. Quelli che mancavano vengono tolti.
    ///
    /// Se uno non si può riscrivere, per esempio perché un altro programma lo tiene aperto o lo ha appena salvato,
    /// gli altri tornano comunque. L'errore è il primo che si è incontrato. `seen` è da prima di aver controllato
    /// che i file si possano sostituire: ciò che qualcuno salva dopo resta.
    pub async fn restore(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        seen: &Stamps,
    ) -> Result<(), GitError> {
        let work_tree = work_tree(repository)?;
        let paths = self.0.keys().cloned().collect();
        let Self(current) = Self::read_all(git, repository, paths, Purpose::Recognise).await?;
        let changed = self.0.iter();
        let changed = changed.filter(|(path, content)| current.get(path) != Some(content));
        let mut writer = BatchWriter::default();
        let mut outcome = Ok(());
        // Prima i file da togliere: il posto di uno può servire alla cartella di un altro.
        let (missing, written): (Vec<_>, Vec<_>) =
            changed.partition(|(_, content)| **content == Content::Absent);
        for (path, content) in missing.into_iter().chain(written) {
            let seen = seen.of_file(path);
            outcome = outcome.and(content.put_back(work_tree, path, seen, &mut writer));
        }
        if writer.is_empty() {
            return outcome;
        }
        let written = write_objects(git.reader(), repository, writer).await;
        outcome.and(written)
    }
}

/// Chiede a git i contenuti che `writer` aspetta, e li scrive.
async fn write_objects(
    git: &Git,
    repository: &RepositoryLayout,
    mut writer: BatchWriter,
) -> Result<(), GitError> {
    let reading = git.reading(repository, "cat-file", ["--batch"]);
    let reading = reading.of_real_objects();
    let reading = reading.about(writer.request().into_bytes());
    let mut answer = Ok(());
    reading
        .stream(|part| {
            if answer.is_ok() {
                answer = writer.receive(part);
            }
        })
        .await?;
    answer.and_then(|()| writer.finish())
}

impl Content {
    /// Rimette subito un file che si può scrivere senza git. Gli altri li scriverà `writer`, quando il
    /// contenuto arriva. `seen` è quando è stato scritto ciò che si sostituisce.
    fn put_back(
        &self,
        work_tree: &Path,
        path: &RepositoryPath,
        seen: Stamp,
        writer: &mut BatchWriter,
    ) -> Result<(), GitError> {
        let file = work_tree.join(path.as_str());
        let is_folder = WorkFile::find(work_tree, path) == WorkFile::Folder;
        if is_folder && *self != Self::Absent && !leave_place(&file) {
            let reason = format!("a folder with other files is in the place of {path}");
            return Err(GitError::Outdated { reason });
        }
        match self {
            Self::Unreadable => {
                let reason = format!("there is no copy of {path}");
                Err(GitError::Outdated { reason })
            }
            Self::Absent => {
                if !is_folder {
                    replacing::remove(&file, seen)?;
                }
                work_file::remove_empty_folders(work_tree, &file);
                Ok(())
            }
            Self::Link { target } => {
                make_folder_for(&file)?;
                replacing::replace_with_link(&file, seen, target)
            }
            Self::File {
                object,
                is_executable,
            } => {
                make_folder_for(&file)?;
                writer.expect(*object, file, *is_executable, seen);
                Ok(())
            }
        }
    }
}

fn work_tree(repository: &RepositoryLayout) -> Result<&Path, GitError> {
    repository
        .work_tree()
        .ok_or_else(|| GitError::WithoutWorkTree {
            directory: repository.root().to_owned(),
        })
}

/// Dove il sistema non distingue le maiuscole due nomi possono portare allo stesso file, per esempio dopo una rinomina
/// che cambia solo quelle. Conta il nome che ha davvero: con l'altro, il file manca.
fn find_all(work_tree: &Path, paths: Vec<RepositoryPath>) -> Vec<(WorkFile, RepositoryPath)> {
    let mut names: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for path in &paths {
        names.entry(folded(path.as_str())).or_default().push(path);
    }
    let mut aliases = BTreeSet::new();
    for group in names.into_values().filter(|group| group.len() > 1) {
        let (exact, others): (Vec<_>, Vec<_>) = group
            .into_iter()
            .partition(|path| is_exact_name(work_tree, path));
        if !exact.is_empty() {
            aliases.extend(others.into_iter().cloned());
        }
    }
    let found = paths.into_iter().map(|path| {
        let file = if aliases.contains(&path) {
            WorkFile::Missing
        } else {
            WorkFile::find(work_tree, &path)
        };
        (file, path)
    });
    found.collect()
}
