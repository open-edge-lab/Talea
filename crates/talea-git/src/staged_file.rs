//! Voci dello stage che riguardano alcuni file.

mod comparing;
mod entries;

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

pub use self::entries::{
    BASE, Entry, OURS, SETTLED, SUBMODULE, THEIRS, read_entries, read_submodules_in,
};
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::registered::Registered;
use crate::runner::{ChangingGit, Git};
use crate::stage::one_per_field;

const UPDATE: &str = "update-index";

/// Tutto ciò che lo stage contiene di un file: una voce, le versioni di un conflitto o niente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedFile {
    path: RepositoryPath,
    entries: Vec<Entry>,
}

impl StagedFile {
    /// Un file con più versioni, ognuna con il suo numero.
    pub(crate) fn in_conflict<'a>(
        path: RepositoryPath,
        versions: impl IntoIterator<Item = (u8, &'a Registered)>,
    ) -> Self {
        let versions = versions.into_iter();
        let entries = versions.map(|(version, registered)| Entry::of(registered, version));
        Self {
            path,
            entries: entries.collect(),
        }
    }

    pub fn path(&self) -> &RepositoryPath {
        &self.path
    }

    /// Lo stesso file, risolto con questo contenuto.
    #[must_use]
    pub(crate) fn settled_with(&self, content: &Registered) -> Self {
        Self::in_conflict(self.path.clone(), [(SETTLED, content)])
    }

    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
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
    /// Come li registra un commit. Quelli che non contiene non saranno nemmeno nello stage.
    pub(crate) fn registered(
        files: &ChosenFiles,
        registered: &BTreeMap<String, Registered>,
    ) -> Self {
        let files = files.iter().map(|path| {
            let known = registered.get(path.as_str());
            let entries = known.map(|known| Entry::of(known, SETTLED));
            (path.clone(), entries.into_iter().collect())
        });
        Self(files.collect())
    }

    pub async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        files: &ChosenFiles,
    ) -> Result<Self, GitError> {
        let names: Vec<_> = files.names().collect();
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

    /// Senza le voci dei file indicati.
    #[must_use]
    pub fn without(mut self, names: &BTreeSet<String>) -> Self {
        self.0.retain(|path, _| !names.contains(path.as_str()));
        self
    }

    /// Per i file che ci sono anche in uno stage più recente, vale quello.
    pub fn update(&mut self, newer: Self) {
        self.0.extend(newer.0);
    }

    /// Contenuti di tutte le voci, versioni di un conflitto comprese.
    pub(crate) fn objects(&self) -> impl Iterator<Item = ObjectId> {
        self.0.values().flatten().map(|entry| entry.object)
    }

    /// Vero se lo stage contiene il file.
    pub fn contains(&self, path: &RepositoryPath) -> bool {
        self.0.get(path).is_some_and(|entries| !entries.is_empty())
    }

    /// Vero se lo stage lo conosce come un altro repository, fermo su un commit.
    pub(crate) fn is_submodule(&self, path: &RepositoryPath) -> bool {
        let mut entries = self.0.get(path).into_iter().flatten();
        entries.any(|entry| entry.mode == SUBMODULE)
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
