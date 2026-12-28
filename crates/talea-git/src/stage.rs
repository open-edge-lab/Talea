//! Che cosa entra nel prossimo commit.

use std::path::Path;

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::runner::ChangingGit;
use crate::work_file::is_repository;

/// Mette in stage i file così come sono adesso, anche se sono nuovi o eliminati.
pub async fn stage_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let is_nested = |path: &&RepositoryPath| is_repository(repository.root(), path);
    let (nested, files): (Vec<_>, Vec<_>) = files.iter().partition(is_nested);
    if !nested.is_empty() {
        // Di un altro repository si registra solo il commit. `git add` ci entrerebbe per cercare delle
        // modifiche, e avvierebbe i programmi della sua configurazione.
        let change = git.change(repository, "update-index", ["--add", "-z", "--stdin"]);
        change.about(one_per_field(nested)).run().await?;
    }
    if files.is_empty() {
        return Ok(());
    }
    // I file li ha scelti l'utente: vanno bene anche quelli che uno sparse checkout terrebbe fuori dal disco.
    let change = git.change(repository, "add", ["--all", "--sparse"]);
    let names = files.into_iter().map(RepositoryPath::as_str);
    let staged = change.on_files(names).run().await;
    staged.map(drop).map_err(outdated_if_missing)
}

/// Dice di nuovo allo stage che dei file esistono, senza il contenuto (`git add -N`). Quelli che conosce già restano
/// come sono; uno ignorato lo aveva annunciato apposta l'utente.
pub async fn announce_again(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let change = git.change(repository, "add", ["--force", "--intent-to-add"]);
    change.on_files(files.names()).run().await.map(drop)
}

/// Elenco di file per i comandi che li ricevono separati da uno zero.
pub(crate) fn one_per_field<'a>(paths: impl IntoIterator<Item = &'a RepositoryPath>) -> Vec<u8> {
    let paths = paths.into_iter().map(|path| format!("{path}\0"));
    paths.collect::<String>().into_bytes()
}

/// Riporta lo stage dei file all'ultimo commit. I file di lavoro non cambiano.
pub async fn unstage_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let change = git.change(repository, "reset", ["--quiet"]);
    change.on_files(files.names()).run().await.map(drop)
}

/// Lo stesso, in uno stage a parte. Quello del repository non cambia.
pub(crate) async fn unstage_files_in(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
    stage: &Path,
) -> Result<(), GitError> {
    let change = git.change(repository, "reset", ["--quiet"]);
    let change = change.with_stage(stage).without_stage().without_hooks();
    change.on_files(files.names()).run().await.map(drop)
}

/// Un file può sparire fra il momento in cui lo si vede e il clic.
fn outdated_if_missing(error: GitError) -> GitError {
    match error {
        GitError::Failed { stderr, .. } if stderr.contains("did not match any file") => {
            GitError::Outdated { reason: stderr }
        }
        error => error,
    }
}
