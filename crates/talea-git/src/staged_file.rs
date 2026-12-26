//! Voci dello stage che riguardano un file solo.

use std::collections::BTreeMap;

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::{ChangingGit, Git};

const LIST: &str = "ls-files";

/// Numero di una voce senza conflitti. Le versioni di un file in conflitto sono tre: quella di partenza,
/// la nostra e la loro.
pub const SETTLED: u8 = 0;
pub const OURS: u8 = 2;
pub const THEIRS: u8 = 3;

/// Voce dello stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub mode: String,
    pub object: ObjectId,
    pub version: u8,
}

impl Entry {
    /// Come va scritta per rimetterla nello stage.
    fn describe(&self, path: &RepositoryPath) -> String {
        let Self {
            mode,
            object,
            version,
        } = self;
        format!("{mode} {object} {version}\t{path}\0")
    }
}

/// Tutto ciò che lo stage contiene di un file: una voce, le versioni di un conflitto o niente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedFile {
    path: RepositoryPath,
    entries: Vec<Entry>,
}

impl StagedFile {
    pub fn path(&self) -> &RepositoryPath {
        &self.path
    }

    pub async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
    ) -> Result<Self, GitError> {
        Self::read_as(git, repository, path, "--stage").await
    }

    /// Il conflitto di un file, anche se è già stato risolto.
    pub async fn read_conflict(
        git: &Git,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
    ) -> Result<Self, GitError> {
        for list in ["--unmerged", "--resolve-undo"] {
            let found = Self::read_as(git, repository, path, list).await?;
            if !found.entries.is_empty() {
                return Ok(found);
            }
        }
        Err(GitError::Outdated {
            reason: format!("{path} is not in conflict"),
        })
    }

    async fn read_as(
        git: &Git,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
        list: &str,
    ) -> Result<Self, GitError> {
        let mut found = read_entries(git, repository, list, &[path.as_str()]).await?;
        Ok(Self {
            path: path.clone(),
            entries: found.remove(path.as_str()).unwrap_or_default(),
        })
    }

    /// Rimette nello stage proprio queste voci, al posto di quelle che ci sono.
    pub async fn restore(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        let Self { path, entries } = self;
        // Prima si toglie tutto: con tutti zeri e un modo zero.
        let length = entries
            .first()
            .map_or(40, |entry| entry.object.to_string().len());
        let mut input = format!("0 {}\t{path}\0", "0".repeat(length));
        input.extend(entries.iter().map(|entry| entry.describe(path)));
        let arguments = ["-z", "--index-info"];
        let change = git.change(repository, "update-index", arguments);
        change.about(input.into_bytes()).run().await?;
        // Senza, git rileggerebbe il file a ogni comando. Risponde con un errore se è modificato.
        let refresh = git.change(repository, "update-index", ["-q", "--refresh"]);
        refresh.answer().await.map(drop)
    }

    pub fn version(&self, version: u8) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.version == version)
    }

    pub fn is_missing(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn has_conflict(&self) -> bool {
        self.entries.iter().any(|entry| entry.version != SETTLED)
    }

    /// Lo stesso file, risolto con una delle due versioni.
    #[must_use]
    pub fn settled_on(&self, version: u8) -> Self {
        let chosen = self.version(version).cloned();
        let entries = chosen.map(|entry| Entry {
            version: SETTLED,
            ..entry
        });
        Self {
            path: self.path.clone(),
            entries: entries.into_iter().collect(),
        }
    }
}

/// Voci di un elenco dello stage, per file. Senza nomi, quelle di tutti i file.
pub async fn read_entries(
    git: &Git,
    repository: &RepositoryLayout,
    list: &str,
    names: &[&str],
) -> Result<BTreeMap<String, Vec<Entry>>, GitError> {
    let arguments = [list, "-z", "--"].into_iter().chain(names.iter().copied());
    let output = git.reading(repository, LIST, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let mut entries: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for line in output.split_terminator('\0') {
        let (path, entry) = parse_entry(line).ok_or_else(|| GitError::InvalidOutput {
            command: LIST,
            reason: format!("unexpected entry {line:?}"),
        })?;
        entries.entry(path.to_owned()).or_default().push(entry);
    }
    Ok(entries)
}

/// `<modo> <oggetto> <versione>`, un tab e il percorso.
fn parse_entry(line: &str) -> Option<(&str, Entry)> {
    let (description, path) = line.split_once('\t')?;
    let mut fields = description.split(' ');
    let mode = fields.next()?.to_owned();
    let object = ObjectId::parse(fields.next()?)?;
    let version = fields.next()?.parse().ok()?;
    let entry = Entry {
        mode,
        object,
        version,
    };
    Some((path, entry))
}
