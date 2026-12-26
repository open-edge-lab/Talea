//! Voci dello stage che riguardano alcuni file.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::{ChangingGit, Git};
use crate::stage::one_per_field;

const LIST: &str = "ls-files";
const UPDATE: &str = "update-index";

/// Con più file di così i nomi non starebbero nella riga di comando: si legge tutto lo stage.
const MOST_NAMES: usize = 100;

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
        restore_all(git, repository, [(&self.path, &self.entries)].into_iter()).await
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

/// Tutto ciò che lo stage contiene di alcuni file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StagedFiles(BTreeMap<RepositoryPath, Vec<Entry>>);

impl StagedFiles {
    pub async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        files: &ChosenFiles,
    ) -> Result<Self, GitError> {
        let mut names: Vec<_> = files.names().collect();
        if names.len() > MOST_NAMES {
            names.clear();
        }
        let found = read_entries(git, repository, "--stage", &names).await?;
        // Lo stesso file può comparire più volte fra quelli scelti.
        let files = files.iter().map(|path| {
            let entries = found.get(path.as_str()).cloned().unwrap_or_default();
            (path.clone(), entries)
        });
        Ok(Self(files.collect()))
    }

    /// Come se lo stage non sapesse nulla di questi file. Di uno annunciato con `git add -N` conosce solo il
    /// nome, ma lo elenca come se fosse vuoto: rimettercelo così registrerebbe un file vuoto.
    #[must_use]
    pub fn forgetting(mut self, names: &BTreeSet<&str>) -> Self {
        for (path, entries) in &mut self.0 {
            if names.contains(path.as_str()) {
                entries.clear();
            }
        }
        self
    }

    /// Solo le voci dei file indicati.
    #[must_use]
    pub fn only<'a>(&self, files: impl IntoIterator<Item = &'a RepositoryPath>) -> Self {
        let files = files.into_iter();
        let known = files.filter_map(|path| self.0.get_key_value(path));
        let known = known.map(|(path, entries)| (path.clone(), entries.clone()));
        Self(known.collect())
    }

    /// Vero se lo stage contiene il file.
    pub fn contains(&self, path: &RepositoryPath) -> bool {
        self.0.get(path).is_some_and(|entries| !entries.is_empty())
    }

    /// Vero se di un file contengono la stessa cosa.
    pub fn is_same_for(&self, path: &RepositoryPath, other: &Self) -> bool {
        self.0.get(path) == other.0.get(path)
    }

    /// File che non sono come in nessuno dei due momenti.
    pub fn unlike(&self, one: &Self, other: &Self) -> Vec<RepositoryPath> {
        let files = self.0.keys();
        let unlike = files.filter(|path| {
            let mut moments = [one, other].into_iter();
            !moments.any(|moment| self.is_same_for(path, moment))
        });
        unlike.cloned().collect()
    }

    /// Rimette nello stage proprio queste voci. Gli altri file restano come sono.
    pub async fn restore(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        if self.0.is_empty() {
            return Ok(());
        }
        restore_all(git, repository, self.0.iter()).await
    }

    /// Come chiedere a `git update-index` di rimettere queste voci in uno stage qualsiasi.
    pub(crate) fn request(&self) -> (Vec<&'static str>, Vec<u8>) {
        request_for(self.0.iter())
    }
}

async fn restore_all<'a>(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: impl Iterator<Item = (&'a RepositoryPath, &'a Vec<Entry>)> + Clone,
) -> Result<(), GitError> {
    let (arguments, input) = request_for(files);
    let change = git.change(repository, UPDATE, arguments);
    change.about(input).run().await?;
    // Senza, git rileggerebbe i file a ogni comando. Risponde con un errore se qualcuno è modificato, e
    // qui è normale.
    let refresh = git.change(repository, UPDATE, ["-q", "--refresh"]);
    refresh.answer().await.map(drop)
}

/// Opzioni e dati con cui `git update-index` rimette in uno stage proprio queste voci.
fn request_for<'a>(
    files: impl Iterator<Item = (&'a RepositoryPath, &'a Vec<Entry>)> + Clone,
) -> (Vec<&'static str>, Vec<u8>) {
    let mut entries = files.clone().flat_map(|(_, entries)| entries);
    if let Some(entry) = entries.next() {
        // Prima si toglie tutto, con un modo zero e un identificatore di soli zeri.
        let nothing = "0".repeat(entry.object.to_string().len());
        let removals = files.clone();
        let removals = removals.map(|(path, _)| format!("0 {nothing}\t{path}\0"));
        let mut input: String = removals.collect();
        for (path, entries) in files {
            input.extend(entries.iter().map(|entry| entry.describe(path)));
        }
        (vec!["-z", "--index-info"], input.into_bytes())
    } else {
        let paths = one_per_field(files.map(|(path, _)| path));
        (vec!["--force-remove", "-z", "--stdin"], paths)
    }
}

/// File di cui si è chiesto a git di non guardare le modifiche, con `git update-index --assume-unchanged` o
/// `--skip-worktree`. Con uno sparse checkout sono anche quelli che non ci sono.
pub async fn read_hidden(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<String>, GitError> {
    let output = git.reading(repository, LIST, ["-v", "-z"]).output().await?;
    let output = String::from_utf8_lossy(&output);
    // Per ogni file una lettera, minuscola per i primi e `S` per i secondi, uno spazio e il nome.
    let hidden = output.split_terminator('\0').filter_map(|line| {
        let (tag, path) = line.split_once(' ')?;
        let is_hidden = tag == "S" || tag.starts_with(|tag: char| tag.is_ascii_lowercase());
        is_hidden.then(|| path.to_owned())
    });
    Ok(hidden.collect())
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
