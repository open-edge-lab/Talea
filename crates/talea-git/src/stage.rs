//! Che cosa entra nel prossimo commit.

use std::path::Path;
use std::time::Instant;

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

use crate::conflicts::refuse_open_conflicts;
use crate::error::GitError;
use crate::runner::{Change, ChangingGit, PATIENCE};
use crate::work_file::is_repository;

/// Mette in stage i file così come sono adesso, anche se sono nuovi o eliminati.
pub async fn stage_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let (nested, files) = apart_from_nested(repository, files);
    if !nested.is_empty() {
        add_nested(git, repository, nested).run().await?;
    }
    if files.is_empty() {
        return Ok(());
    }
    let staged = add(git, repository, files).run().await;
    staged.map(drop).map_err(outdated_if_missing)
}

/// Come [`stage_files`], ma si rifiuta se uno mostra ancora tutte e due le versioni di un conflitto: git lo darebbe per
/// risolto, e finirebbe così nel commit. Si guarda quando nessun altro può più cambiare lo stage.
pub async fn stage_resolved_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let (nested, files) = apart_from_nested(repository, files);
    if !nested.is_empty() {
        add_nested(git, repository, nested).run().await?;
    }
    if files.is_empty() {
        return Ok(());
    }
    let give_up = Instant::now() + PATIENCE;
    loop {
        let check = refuse_open_conflicts(git.reader(), repository, &files);
        let staged = add(git, repository, files.iter().copied()).run_if(check);
        let staged = staged.await;
        // Lo ha preso qualcun altro mentre il comando partiva.
        if matches!(staged, Err(GitError::Busy { .. })) && Instant::now() < give_up {
            continue;
        }
        return staged.map_err(outdated_if_missing);
    }
}

/// I repository che si trovano in questo, e gli altri file.
fn apart_from_nested<'p>(
    repository: &RepositoryLayout,
    files: &'p ChosenFiles,
) -> (Vec<&'p RepositoryPath>, Vec<&'p RepositoryPath>) {
    let files = files.iter();
    files.partition(|path| is_repository(repository.root(), path))
}

/// Mette un file com'è adesso in uno stage a parte. Quello del repository non cambia.
pub(crate) async fn stage_file_in(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
    stage: &Path,
) -> Result<(), GitError> {
    let change = if is_repository(repository.root(), path) {
        add_nested(git, repository, [path])
    } else {
        add(git, repository, [path])
    };
    let change = change.with_stage(stage).without_stage().without_hooks();
    // Chi chiede a git di fidarsi delle voci appena scritte, senza guardare il disco, qui non registrerebbe nulla.
    let change = change.with_setting("core.ignoreStat", "false".to_owned());
    change.run().await.map(drop).map_err(outdated_if_missing)
}

/// Di un altro repository si registra solo il commit. `git add` ci entrerebbe per cercare delle modifiche, e avvierebbe
/// i programmi della sua configurazione.
fn add_nested<'a, 'p>(
    git: &'a ChangingGit,
    repository: &'a RepositoryLayout,
    files: impl IntoIterator<Item = &'p RepositoryPath>,
) -> Change<'a> {
    let change = git.change(repository, "update-index", ["--add", "-z", "--stdin"]);
    change.about(one_per_field(files))
}

/// Anche i file eliminati, e quelli che uno sparse checkout terrebbe fuori dal disco: li ha scelti l'utente. Senza
/// `--all`, che se l'elenco non arriva prenderebbe tutto.
fn add<'a, 'p>(
    git: &'a ChangingGit,
    repository: &'a RepositoryLayout,
    files: impl IntoIterator<Item = &'p RepositoryPath>,
) -> Change<'a> {
    let change = git.change(repository, "add", ["--sparse"]);
    change.on_files(files.into_iter().map(RepositoryPath::as_str))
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
