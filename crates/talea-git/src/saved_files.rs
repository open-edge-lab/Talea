//! Copie esatte di file di lavoro, tenute fra gli oggetti di git.
//!
//! `git stash` non basta: può cambiare i fine riga, e non funziona senza commit o con dei conflitti. Qui
//! si conservano i byte, senza passare dai filtri. Git elimina gli oggetti che nessuno usa solo dopo due
//! settimane, molto più di quanto dura Annulla.

mod batch;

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
pub struct SavedFiles(Vec<SavedFile>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct SavedFile {
    path: RepositoryPath,
    content: Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Content {
    Missing,
    File {
        object: ObjectId,
        is_executable: bool,
    },
    Link {
        target: PathBuf,
    },
    /// Non è un file: non se ne occupa chi salva dei file.
    Other,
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
        files.all(|file| one.0.contains(file) || other.0.contains(file))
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
                WorkFile::Missing => Content::Missing,
                WorkFile::Folder | WorkFile::Obstructed => Content::Other,
                WorkFile::Link { target } => Content::Link { target },
                WorkFile::File { is_executable } => Content::File {
                    object: objects.next()?,
                    is_executable,
                },
            };
            Some(SavedFile { path, content })
        });
        let saved: Option<Vec<_>> = saved.collect();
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
        let paths = self.0.iter().map(|file| file.path.clone()).collect();
        let Self(current) = Self::read_all(git, repository, paths, Purpose::Recognise).await?;
        let changed = self.0.iter().zip(&current);
        let changed = changed.filter(|(saved, current)| saved != current);
        let mut writer = BatchWriter::default();
        let mut outcome = Ok(());
        // Prima i file da togliere: il posto di uno può servire alla cartella di un altro.
        let (missing, written): (Vec<_>, Vec<_>) =
            changed.partition(|(saved, _)| saved.content == Content::Missing);
        for (saved, current) in missing.into_iter().chain(written) {
            let done = saved.put_back(work_tree, &current.content, &mut writer);
            outcome = outcome.and(done);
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

impl SavedFile {
    /// Rimette subito ciò che non ha un contenuto. Gli altri li scriverà `writer`, quando arriva da git.
    fn put_back(
        &self,
        work_tree: &Path,
        current: &Content,
        writer: &mut BatchWriter,
    ) -> Result<(), GitError> {
        let Self { path, content } = self;
        let file = work_tree.join(path.as_str());
        let failure = |error| GitError::file(&file, error);
        if *current == Content::Other && *content != Content::Other {
            let reason = format!("something else is in the place of {path}");
            return Err(GitError::Outdated { reason });
        }
        match content {
            Content::Other => Ok(()),
            Content::Missing => {
                work_file::remove(&file).map_err(failure)?;
                work_file::remove_empty_folders(work_tree, &file);
                Ok(())
            }
            Content::Link { target } => {
                make_folder_for(&file)?;
                let removed = work_file::remove(&file);
                let linked = removed.and_then(|()| work_file::link(target, &file));
                linked.map_err(failure)
            }
            Content::File {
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
