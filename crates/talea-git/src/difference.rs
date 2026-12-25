//! Lettura delle differenze di un file.

mod parser;

use std::io;
use std::path::{Component, Path};

use talea_core::{CommitId, FileDifference, RepositoryLayout};

use self::parser::parse_difference;
use crate::commit::{COMMIT_CHANGES, COMPARE};
use crate::error::GitError;
use crate::runner::Git;

/// Oltre questa dimensione una differenza non si legge più: si mostra solo che è troppo grande.
const LARGEST_BYTES: u64 = 4 * 1024 * 1024;

/// Il file intero, non solo le righe vicine a quelle cambiate: costa quasi lo stesso, e
/// l'interfaccia può espandere le parti uguali senza chiedere altro.
const FORMAT: &[&str] = &["--patch", "--unified=100000000", "--no-color"];

/// File da confrontare.
#[derive(Debug, Clone, Copy)]
pub struct ComparedFile<'a> {
    /// Percorso relativo alla radice, con `/` come separatore.
    pub path: &'a str,
    /// Nome precedente, se è stato rinominato.
    pub previous_path: Option<&'a str>,
}

/// Che cosa ha cambiato un commit in un file.
pub async fn read_commit_difference(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    file: ComparedFile<'_>,
) -> Result<FileDifference, GitError> {
    let commit = commit.to_string();
    let options = COMMIT_CHANGES.iter().chain(FORMAT).copied();
    let arguments = options.chain([commit.as_str(), "--"]).chain(names(file));
    let output = git
        .read_up_to(LARGEST_BYTES, repository, COMPARE, arguments)
        .await;
    explain(output)
}

/// Che cosa entrerà nel prossimo commit.
pub async fn read_staged_difference(
    git: &Git,
    repository: &RepositoryLayout,
    file: ComparedFile<'_>,
) -> Result<FileDifference, GitError> {
    let base = last_tree(git, repository).await?;
    let options = ["--cached", "--find-renames"];
    let options = options.iter().chain(SAFE).chain(FORMAT).copied();
    let arguments = options.chain([base.as_str(), "--"]).chain(names(file));
    let output = git
        .read_up_to(LARGEST_BYTES, repository, "diff-index", arguments)
        .await;
    explain(output)
}

/// Che cosa è cambiato nella cartella di lavoro e non è in stage.
pub async fn read_unstaged_difference(
    git: &Git,
    repository: &RepositoryLayout,
    path: &str,
) -> Result<FileDifference, GitError> {
    compare_work_tree(git, repository, &[], path).await
}

/// Che cosa cambia in un file in conflitto rispetto alla versione del branch corrente, compresi i
/// segni lasciati da git.
pub async fn read_conflicted_difference(
    git: &Git,
    repository: &RepositoryLayout,
    path: &str,
) -> Result<FileDifference, GitError> {
    compare_work_tree(git, repository, &["--ours"], path).await
}

async fn compare_work_tree(
    git: &Git,
    repository: &RepositoryLayout,
    options: &[&str],
    path: &str,
) -> Result<FileDifference, GitError> {
    let options = options.iter().chain(SAFE).chain(FORMAT).copied();
    let arguments = options.chain(["--", path]);
    let output = git
        .read_content_up_to(LARGEST_BYTES, repository, "diff-files", arguments)
        .await;
    explain(output)
}

const SAFE: &[&str] = &["--no-textconv", "--no-ext-diff"];

fn names(file: ComparedFile<'_>) -> impl Iterator<Item = &str> {
    file.previous_path.into_iter().chain([file.path])
}

/// Contenuto dell'ultimo commit, o quello vuoto se non ne esiste ancora uno.
async fn last_tree(git: &Git, repository: &RepositoryLayout) -> Result<String, GitError> {
    let arguments = ["--verify", "--quiet", "HEAD^{tree}"];
    let output = match git.read(repository, "rev-parse", arguments).await {
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => {
            // Senza dati in ingresso calcola l'identificatore di una cartella vuota.
            git.read(repository, "hash-object", ["-t", "tree", "--stdin"])
                .await?
        }
        output => output?,
    };
    Ok(String::from_utf8_lossy(&output).trim_end().to_owned())
}

fn explain(output: Result<Vec<u8>, GitError>) -> Result<FileDifference, GitError> {
    match output {
        Ok(output) => Ok(parse_difference(&output)),
        Err(GitError::OutputTooLarge { .. }) => Ok(FileDifference::TooLarge),
        Err(error) => Err(error),
    }
}

/// Contenuto di un file che git non conosce ancora.
///
/// Si legge direttamente: è l'unica differenza che non richiede git.
pub async fn read_untracked_file(
    repository: &RepositoryLayout,
    path: &str,
) -> Result<FileDifference, GitError> {
    let RepositoryLayout::WorkTree { work_tree, .. } = repository else {
        return Err(GitError::WithoutWorkTree {
            directory: repository.root().to_owned(),
        });
    };
    let relative = Path::new(path);
    let stays_inside = relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let file = work_tree.join(relative);
    let missing = || GitError::MissingFile { file: file.clone() };
    if !stays_inside || path.is_empty() || leaves_through_link(work_tree, relative).await {
        return Err(missing());
    }
    let kind = tokio::fs::symlink_metadata(&file).await;
    let kind = kind.map_err(|_| missing())?;
    let content = if kind.is_symlink() {
        // Di un collegamento git conserva la destinazione, non ciò che contiene.
        let target = tokio::fs::read_link(&file).await.map_err(|_| missing())?;
        target.to_string_lossy().into_owned().into_bytes()
    } else if kind.len() > LARGEST_BYTES {
        return Ok(FileDifference::TooLarge);
    } else {
        tokio::fs::read(&file)
            .await
            .map_err(|_: io::Error| missing())?
    };
    Ok(FileDifference::of_new_file(&content))
}

/// Vero se una delle cartelle del percorso è un collegamento: porterebbe fuori dal repository.
async fn leaves_through_link(work_tree: &Path, relative: &Path) -> bool {
    let folders = relative.ancestors().skip(1);
    for folder in folders.filter(|folder| !folder.as_os_str().is_empty()) {
        let kind = tokio::fs::symlink_metadata(work_tree.join(folder)).await;
        if kind.is_ok_and(|kind| kind.is_symlink()) {
            return true;
        }
    }
    false
}
