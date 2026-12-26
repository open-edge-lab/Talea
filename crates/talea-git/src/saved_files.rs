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

/// Se tenere il contenuto, per poterlo riscrivere, o solo riconoscerlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Keep,
    Recognise,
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
        let names: Vec<_> = regular.map(|(_, path)| quoted(path.as_str())).collect();
        let mut objects = hash(git, repository, &names, purpose).await?.into_iter();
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
            command: HASH,
            reason: "some files have no identifier".to_owned(),
        })
    }

    /// Riscrive i file com'erano, solo dove sono diversi. Quelli che mancavano vengono tolti.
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
        for (SavedFile { path, content }, current) in changed {
            let file = work_tree.join(path.as_str());
            if current.content == Content::Other {
                let reason = format!("something else is in the place of {path}");
                return Err(GitError::Outdated { reason });
            }
            match content {
                Content::Other => {}
                Content::Missing => {
                    work_file::remove(&file).map_err(|error| GitError::file(&file, error))?;
                }
                Content::Link { target } => {
                    make_folder_for(&file)?;
                    work_file::remove(&file)
                        .and_then(|()| work_file::link(target, &file))
                        .map_err(|error| GitError::file(&file, error))?;
                }
                Content::File {
                    object,
                    is_executable,
                } => {
                    make_folder_for(&file)?;
                    writer.expect(*object, file, *is_executable);
                }
            }
        }
        if writer.is_empty() {
            return Ok(());
        }
        let reading = git.reader().reading(repository, "cat-file", ["--batch"]);
        let reading = reading.about(writer.request().into_bytes());
        let mut outcome = Ok(());
        reading
            .stream(|part| {
                if outcome.is_ok() {
                    outcome = writer.receive(part);
                }
            })
            .await?;
        outcome.and_then(|()| writer.finish())
    }
}

const HASH: &str = "hash-object";

/// Identificatori dei file indicati, uno per riga, nello stesso ordine.
async fn hash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    names: &[String],
    purpose: Purpose,
) -> Result<Vec<ObjectId>, GitError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let keep = (purpose == Purpose::Keep).then_some("-w");
    let arguments = ["--no-filters", "--stdin-paths"].into_iter().chain(keep);
    let output = git
        .reader()
        .reading(repository, HASH, arguments)
        .about(names.join("\n").into_bytes())
        .output()
        .await?;
    let output = String::from_utf8_lossy(&output);
    let objects = output.lines().map(ObjectId::parse);
    objects
        .collect::<Option<_>>()
        .ok_or_else(|| GitError::InvalidOutput {
            command: HASH,
            reason: format!("unexpected answer {output:?}"),
        })
}

/// Un nome per riga: quelli con caratteri che confonderebbero git vanno fra virgolette.
fn quoted(name: &str) -> String {
    if !name.starts_with('"') && !name.contains(['\n', '\r']) {
        return name.to_owned();
    }
    let mut quoted = String::from('"');
    for character in name.chars() {
        match character {
            '"' | '\\' => quoted.extend(['\\', character]),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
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

#[cfg(test)]
mod tests {
    use super::quoted;

    #[test]
    fn only_confusing_names_are_quoted() {
        for plain in ["a b.txt", "però 🌱", "a\\b", "a\"b"] {
            assert_eq!(quoted(plain), plain);
        }
        assert_eq!(quoted("\"a\\b"), r#""\"a\\b""#);
        assert_eq!(quoted("a\nb"), r#""a\nb""#);
    }
}
