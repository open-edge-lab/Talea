//! Riconoscimento del repository a cui appartiene una cartella.

use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::Git;

const COMMAND: &str = "rev-parse";

/// Trova il repository che contiene `directory`, anche partendo da una sua sottocartella.
pub async fn discover_repository(
    git: &Git,
    directory: &Path,
) -> Result<RepositoryLayout, GitError> {
    // Il caso comune si risolve con una sola chiamata.
    match discover_work_tree(git, directory).await {
        Err(GitError::WithoutWorkTree { .. }) => discover_bare(git, directory).await,
        result => result,
    }
}

async fn discover_work_tree(git: &Git, directory: &Path) -> Result<RepositoryLayout, GitError> {
    let questions = ["--show-toplevel", "--git-dir", "--git-common-dir"];
    let output = rev_parse(git, directory, &questions).await?;
    let [work_tree, git_dir, common_dir] = output.as_slice() else {
        return Err(unexpected(&output));
    };
    let (work_tree, git_dir) = (native_path(work_tree), native_path(git_dir));
    if !is_inside(directory, &work_tree) || !leads_to(&work_tree, &git_dir) {
        return Err(GitError::WorkTreeElsewhere { work_tree });
    }
    Ok(RepositoryLayout::WorkTree {
        work_tree,
        git_dir,
        common_dir: native_path(common_dir),
    })
}

/// Un repository può dichiarare che i suoi file sono altrove (`core.worktree`): Talea mostrerebbe, e
/// scarterebbe, quelli di una cartella che non c'entra.
fn is_inside(directory: &Path, work_tree: &Path) -> bool {
    match (directory.canonicalize(), work_tree.canonicalize()) {
        (Ok(directory), Ok(work_tree)) => directory.starts_with(work_tree),
        _ => false,
    }
}

/// Falso se dalla cartella di lavoro non si torna a questo repository. Se ce n'è un altro, chi modifica lascia che git
/// cerchi da sé e lavorerebbe su quello, con hook e filtri che nessuno ha visto. Se non ce n'è nessuno, quella cartella
/// non sa di essere di qualcuno: un clone può contenere fra i suoi file un repository che ne indica una più in alto, fino
/// a quella personale dell'utente. Un file chiamato `.git` invece non può arrivare con un clone.
fn leads_to(work_tree: &Path, git_dir: &Path) -> bool {
    let link = work_tree.join(".git");
    let Ok(found) = std::fs::metadata(&link) else {
        return false;
    };
    let target = if found.is_dir() {
        link
    } else {
        let content = std::fs::read(&link).unwrap_or_default();
        let content = String::from_utf8_lossy(&content);
        let Some(target) = content.strip_prefix("gitdir:") else {
            return false;
        };
        work_tree.join(target.trim())
    };
    match (target.canonicalize(), git_dir.canonicalize()) {
        (Ok(target), Ok(git_dir)) => target == git_dir,
        _ => false,
    }
}

/// Anche la cartella `.git` di un repository normale è senza cartella di lavoro, ma non è un
/// repository a sé.
async fn discover_bare(git: &Git, directory: &Path) -> Result<RepositoryLayout, GitError> {
    let questions = ["--is-bare-repository", "--git-dir", "--git-common-dir"];
    let output = rev_parse(git, directory, &questions).await?;
    let [is_bare, git_dir, common_dir] = output.as_slice() else {
        return Err(unexpected(&output));
    };
    // Un file `commondir` può portare a un altro repository, che nessuno ha scelto di aprire.
    let is_whole = native_path(git_dir) == native_path(common_dir);
    match is_bare.as_str() {
        "true" if is_whole => Ok(RepositoryLayout::Bare {
            git_dir: native_path(git_dir),
        }),
        "true" | "false" => Err(GitError::WithoutWorkTree {
            directory: directory.to_owned(),
        }),
        _ => Err(unexpected(&output)),
    }
}

async fn rev_parse(
    git: &Git,
    directory: &Path,
    questions: &[&str],
) -> Result<Vec<String>, GitError> {
    let arguments = ["--path-format=absolute"].iter().chain(questions);
    let output = git
        .search(directory, COMMAND, arguments)
        .await
        .map_err(|error| explain_failure(error, directory))?;
    let text = String::from_utf8(output).map_err(|_| GitError::InvalidOutput {
        command: COMMAND,
        reason: "the repository path is not valid UTF-8".to_owned(),
    })?;
    Ok(text.lines().map(str::to_owned).collect())
}

/// Distingue i fallimenti previsti da quelli generici, leggendo il messaggio di git.
fn explain_failure(error: GitError, directory: &Path) -> GitError {
    let GitError::Failed { stderr, .. } = &error else {
        return error;
    };
    let directory = directory.to_owned();
    if stderr.contains("not a git repository") {
        GitError::NotARepository { directory }
    } else if stderr.contains("dubious ownership") || stderr.contains("unsafe repository") {
        GitError::NotTrusted { directory }
    } else if stderr.contains("must be run in a work tree") {
        GitError::WithoutWorkTree { directory }
    } else {
        error
    }
}

/// Su Windows git scrive i percorsi con `/`: li riporta alla forma del sistema.
fn native_path(path: &str) -> PathBuf {
    Path::new(path).components().collect()
}

fn unexpected(lines: &[String]) -> GitError {
    GitError::InvalidOutput {
        command: COMMAND,
        reason: format!("unexpected answer {lines:?}"),
    }
}
