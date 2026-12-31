//! Voci che tornano nello stage, al posto di quelle che ci sono.

use std::path::Path;

use talea_core::{RepositoryLayout, RepositoryPath};

use super::{Entry, StagedFile, StagedFiles};
use crate::error::GitError;
use crate::runner::ChangingGit;
use crate::stage::one_per_field;

const UPDATE: &str = "update-index";

/// Dopo aver scritto delle voci: senza, git rileggerebbe i file a ogni comando. Risponde con un errore se qualcuno è
/// modificato, e qui è normale.
const REFRESH: [&str; 2] = ["-q", "--refresh"];

impl StagedFile {
    /// Rimette nello stage proprio queste voci, al posto di quelle che ci sono.
    pub async fn restore(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        restore_all(git, repository, [(&self.path, &self.entries)].into_iter()).await
    }

    /// Come [`Self::restore`], in uno stage a parte. Quello del repository non cambia.
    pub(crate) async fn restore_in(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        stage: &Path,
    ) -> Result<(), GitError> {
        let (arguments, input) = request_for([(&self.path, &self.entries)].into_iter());
        let change = git.change(repository, UPDATE, arguments).about(input);
        let change = change.with_stage(stage).without_stage().without_hooks();
        change.run().await.map(drop)
    }

    /// Come chiedere a `git update-index --index-info` di tenere di questo file solo queste voci.
    pub(crate) fn request(&self, id_length: usize) -> Vec<u8> {
        let mut request = removal_of(&self.path, id_length);
        request.extend(self.entries.iter().map(|entry| entry.describe(&self.path)));
        request.into_bytes()
    }
}

impl StagedFiles {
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
    let refresh = git.change(repository, UPDATE, REFRESH);
    refresh.answer().await.map(drop)
}

/// Da chiamare quando lo stage è già cambiato: se non riesce, git ci metterà solo un po' di più.
pub(crate) async fn refresh_if_possible(git: &ChangingGit, repository: &RepositoryLayout) {
    let refresh = git.change(repository, UPDATE, REFRESH).without_stage();
    if let Err(error) = refresh.answer().await {
        tracing::debug!(%error, "the stage was not refreshed");
    }
}

/// Opzioni e dati con cui `git update-index` rimette in uno stage proprio queste voci.
fn request_for<'a>(
    files: impl Iterator<Item = (&'a RepositoryPath, &'a Vec<Entry>)> + Clone,
) -> (Vec<&'static str>, Vec<u8>) {
    let mut entries = files.clone().flat_map(|(_, entries)| entries);
    if let Some(entry) = entries.next() {
        // Prima si toglie tutto.
        let id_length = entry.object.to_string().len();
        let removals = files.clone();
        let removals = removals.map(|(path, _)| removal_of(path, id_length));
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

/// Un file che lo stage non deve più contenere: un modo zero, e un identificatore di soli zeri.
fn removal_of(path: &RepositoryPath, id_length: usize) -> String {
    let nothing = "0".repeat(id_length);
    format!("0 {nothing}\t{path}\0")
}
