//! Lettura delle differenze di un file.

mod lines;
mod parser;

use std::ffi::OsStr;
use std::path::Path;

use talea_core::{CommitId, FileDifference, RepositoryLayout, RepositoryPath};
use tokio::io::AsyncReadExt;

pub(crate) use self::parser::version_of;
use self::parser::{Patch, describe};
use crate::commit::{COMMIT_CHANGES, COMPARE, ends};
use crate::error::GitError;
use crate::runner::Git;

/// Oltre questa dimensione una differenza non si legge più: si mostra solo che è troppo grande.
pub(crate) const LARGEST_BYTES: u64 = 4 * 1024 * 1024;

/// Il file intero, non solo le righe vicine a quelle cambiate: costa quasi lo stesso, e
/// l'interfaccia può espandere le parti uguali senza chiedere altro.
const FORMAT: &[&str] = &["--patch", "--unified=100000000", "--no-color"];

pub use self::lines::{
    LineChoice, LineDiscard, read_line_discard, stage_lines, unstage_lines, write_work_file,
};

/// File da confrontare.
#[derive(Debug, Clone, Copy)]
pub struct ComparedFile<'a> {
    pub path: &'a RepositoryPath,
    /// Nome precedente, se è stato rinominato.
    pub previous_path: Option<&'a RepositoryPath>,
}

/// Che cosa ha cambiato un commit in un file rispetto al precedente, o a `since` se c'è.
pub async fn read_commit_difference(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    since: Option<CommitId>,
    file: ComparedFile<'_>,
) -> Result<FileDifference, GitError> {
    let options = COMMIT_CHANGES.iter().chain(FORMAT).copied();
    let arguments = options.map(str::to_owned).chain(ends(commit, since));
    let files = ["--"].into_iter().chain(names(file)).map(str::to_owned);
    let arguments = arguments.chain(files);
    let reading = git.reading(repository, COMPARE, arguments);
    let reading = reading.of_commit(commit).up_to(LARGEST_BYTES);
    explain(reading.output().await, Choices::None)
}

/// Che cosa entrerà nel prossimo commit.
pub async fn read_staged_difference(
    git: &Git,
    repository: &RepositoryLayout,
    file: ComparedFile<'_>,
) -> Result<FileDifference, GitError> {
    explain(staged_patch(git, repository, file).await, Choices::Lines)
}

async fn staged_patch(
    git: &Git,
    repository: &RepositoryLayout,
    file: ComparedFile<'_>,
) -> Result<Vec<u8>, GitError> {
    let base = last_tree(git, repository).await?;
    let options = ["--cached", "--find-renames"];
    let options = options.iter().chain(SAFE).chain(FORMAT).copied();
    let arguments = options.chain([base.as_str(), "--"]).chain(names(file));
    let reading = git.reading(repository, "diff-index", arguments);
    reading.up_to(LARGEST_BYTES).output().await
}

/// Che cosa è cambiato nella cartella di lavoro e non è in stage.
pub async fn read_unstaged_difference(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<FileDifference, GitError> {
    explain(unstaged_patch(git, repository, path).await, Choices::Lines)
}

async fn unstaged_patch(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<Vec<u8>, GitError> {
    compare_work_tree(git, repository, &[], path).await
}

/// Che cosa cambia in un file in conflitto rispetto alla versione del branch corrente, compresi i
/// segni lasciati da git.
pub async fn read_conflicted_difference(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<FileDifference, GitError> {
    let output = compare_work_tree(git, repository, &["--ours"], path).await;
    explain(output, Choices::None)
}

async fn compare_work_tree(
    git: &Git,
    repository: &RepositoryLayout,
    options: &[&str],
    path: &RepositoryPath,
) -> Result<Vec<u8>, GitError> {
    let options = options.iter().chain(SAFE).chain(FORMAT).copied();
    let arguments = options.chain(["--", path.as_str()]);
    let reading = git.reading(repository, "diff-files", arguments);
    let reading = reading.of_work_files().up_to(LARGEST_BYTES);
    reading.output().await
}

const SAFE: &[&str] = &[
    "--no-textconv",
    "--no-ext-diff",
    // Di un submodule conta il commit registrato: entrarci userebbe i suoi filtri.
    "--ignore-submodules=dirty",
];

fn names(file: ComparedFile<'_>) -> impl Iterator<Item = &str> {
    let names = file.previous_path.into_iter().chain([file.path]);
    names.map(RepositoryPath::as_str)
}

/// Contenuto dell'ultimo commit, o quello vuoto se non ne esiste ancora uno.
async fn last_tree(git: &Git, repository: &RepositoryLayout) -> Result<String, GitError> {
    let arguments = ["--verify", "--quiet", "HEAD^{tree}"];
    let head = git.reading(repository, "rev-parse", arguments);
    let output = match head.output().await {
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => {
            // Senza dati in ingresso calcola l'identificatore di una cartella vuota.
            let empty = ["-t", "tree", "--stdin"];
            git.reading(repository, "hash-object", empty)
                .output()
                .await?
        }
        output => output?,
    };
    Ok(String::from_utf8_lossy(&output).trim_end().to_owned())
}

/// Che cosa si può fare con una differenza, oltre a guardarla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choices {
    None,
    /// Metterne in stage, togliere o scartare alcune righe.
    Lines,
}

fn explain(
    output: Result<Vec<u8>, GitError>,
    choices: Choices,
) -> Result<FileDifference, GitError> {
    match output {
        Ok(output) => {
            let version = (choices == Choices::Lines).then(|| version_of(&output));
            Ok(describe(&Patch::parse(&output), version))
        }
        Err(GitError::OutputTooLarge { .. }) => Ok(FileDifference::TooLarge),
        Err(error) => Err(error),
    }
}

/// Contenuto di un file che git non conosce ancora.
///
/// Si legge direttamente: è l'unica differenza che non richiede git.
pub async fn read_untracked_file(
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<FileDifference, GitError> {
    let NewFile { content, is_link } = read_new_file(repository, path).await?;
    if content.len() as u64 > LARGEST_BYTES {
        return Ok(FileDifference::TooLarge);
    }
    let version = (!is_link).then(|| version_of(&content));
    Ok(FileDifference::of_new_file(&content, version))
}

/// File che git non conosce, letto dal disco.
struct NewFile {
    content: Vec<u8>,
    /// Vero per un collegamento: il contenuto è la destinazione.
    is_link: bool,
}

async fn read_new_file(
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<NewFile, GitError> {
    let work_tree = repository
        .work_tree()
        .ok_or_else(|| GitError::WithoutWorkTree {
            directory: repository.root().to_owned(),
        })?;
    let file = work_tree.join(path.as_str());
    let found = if belongs_to_work_tree(work_tree, &file).await {
        read_file(&file).await
    } else {
        None
    };
    found.ok_or(GitError::MissingFile { file })
}

/// Falso se un collegamento porta fuori dalla cartella di lavoro, o se il file fa parte dei dati di
/// git, che possono contenere credenziali.
///
/// I nomi si leggono dal disco: su Windows la cartella `.git` risponde anche a `GIT~1` e `.git.`.
async fn belongs_to_work_tree(work_tree: &Path, file: &Path) -> bool {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return false;
    };
    let real = tokio::try_join!(
        tokio::fs::canonicalize(work_tree),
        tokio::fs::canonicalize(folder)
    );
    let is_git = |name: &OsStr| name.eq_ignore_ascii_case(".git");
    real.is_ok_and(|(work_tree, folder)| {
        let inside = folder.strip_prefix(work_tree);
        !is_git(name) && inside.is_ok_and(|inside| !inside.iter().any(is_git))
    })
}

/// Contenuto di un file normale, o niente se non lo è. Oltre la dimensione massima ne legge solo
/// quanto basta per accorgersene.
async fn read_file(file: &Path) -> Option<NewFile> {
    let kind = tokio::fs::symlink_metadata(file).await.ok()?;
    if kind.is_symlink() {
        // Di un collegamento git conserva la destinazione, non ciò che contiene.
        let target = tokio::fs::read_link(file).await.ok()?;
        return Some(NewFile {
            content: target.to_string_lossy().into_owned().into_bytes(),
            is_link: true,
        });
    }
    if !kind.is_file() {
        // Aprire una pipe bloccherebbe la lettura finché qualcuno non ci scrive.
        return None;
    }
    let mut content = Vec::new();
    let opened = tokio::fs::File::open(file).await.ok()?;
    let mut limited = opened.take(LARGEST_BYTES + 1);
    limited.read_to_end(&mut content).await.ok()?;
    Some(NewFile {
        content,
        is_link: false,
    })
}
