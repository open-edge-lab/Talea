//! Copie esatte di file di lavoro, tenute fra gli oggetti di git.
//!
//! `git stash` non basta: può cambiare i fine riga, e non funziona senza commit o con dei conflitti. Qui
//! si conservano i byte, senza passare dai filtri. Git elimina gli oggetti che nessuno usa solo dopo due
//! settimane, molto più di quanto dura Annulla.

mod batch;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

use self::batch::BatchWriter;
use crate::error::GitError;
use crate::hashing::{Purpose, hash_files};
use crate::object_id::ObjectId;
use crate::runner::ChangingGit;
use crate::work_file::{self, WorkFile};

/// Alcuni file di lavoro com'erano in un certo momento, compresi quelli che mancavano.
#[derive(Debug, Clone, PartialEq, Eq)]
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

    /// Vero se ogni file è come in uno dei due momenti: per esempio dopo un ritorno indietro che si è
    /// fermato a metà, e che si può ripetere.
    pub fn is_between(&self, one: &Self, other: &Self) -> bool {
        let mut files = self.0.iter();
        files.all(|(path, content)| {
            [one, other]
                .iter()
                .any(|moment| moment.0.get(path) == Some(content))
        })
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
        let found: Vec<_> = paths
            .into_iter()
            .map(|path| (WorkFile::find(work_tree, &path), path))
            .collect();
        let regular = found
            .iter()
            .filter(|(file, _)| matches!(file, WorkFile::File { .. }));
        let names: Vec<_> = regular.map(|(_, path)| path.to_string()).collect();
        let objects = hash_files(git.reader(), repository, &names, purpose).await?;
        let mut objects = objects.into_iter();
        let saved = found.into_iter().map(|(file, path)| {
            let content = match file {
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

    /// Riscrive i file com'erano, solo dove sono diversi. Quelli che mancavano vengono tolti.
    ///
    /// Se uno non si può riscrivere, per esempio perché un altro programma lo tiene aperto, gli altri
    /// tornano comunque. L'errore è il primo che si è incontrato.
    pub async fn restore(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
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
            outcome = outcome.and(content.put_back(work_tree, path, &mut writer));
        }
        if writer.is_empty() {
            return outcome;
        }
        let reading = git.reader().reading(repository, "cat-file", ["--batch"]);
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
        outcome.and(answer).and_then(|()| writer.finish())
    }
}

impl Content {
    /// Rimette subito un file che si può scrivere senza git. Gli altri li scriverà `writer`, quando il
    /// contenuto arriva.
    fn put_back(
        &self,
        work_tree: &Path,
        path: &RepositoryPath,
        writer: &mut BatchWriter,
    ) -> Result<(), GitError> {
        let file = work_tree.join(path.as_str());
        let failure = |error| GitError::file(&file, error);
        let is_folder = WorkFile::find(work_tree, path) == WorkFile::Folder;
        if is_folder && *self != Self::Absent && std::fs::remove_dir(&file).is_err() {
            let reason = format!("a folder with other files is in the place of {path}");
            return Err(GitError::Outdated { reason });
        }
        match self {
            Self::Absent => {
                work_file::remove(&file).map_err(failure)?;
                work_file::remove_empty_folders(work_tree, &file);
                Ok(())
            }
            Self::Link { target } => {
                make_folder_for(&file)?;
                let removed = work_file::remove(&file);
                let linked = removed.and_then(|()| work_file::link(target, &file));
                linked.map_err(failure)
            }
            Self::File {
                object,
                is_executable,
            } => {
                make_folder_for(&file)?;
                writer.expect(*object, file, *is_executable);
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

fn make_folder_for(file: &Path) -> Result<(), GitError> {
    let folder = file.parent().unwrap_or(file);
    std::fs::create_dir_all(folder).map_err(|error| GitError::file(file, error))
}
