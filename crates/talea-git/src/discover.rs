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
    Ok(RepositoryLayout::WorkTree {
        work_tree: native_path(work_tree),
        git_dir: native_path(git_dir),
        common_dir: native_path(common_dir),
    })
}

/// Anche la cartella `.git` di un repository normale è senza cartella di lavoro, ma non è un
/// repository a sé.
async fn discover_bare(git: &Git, directory: &Path) -> Result<RepositoryLayout, GitError> {
    let output = rev_parse(git, directory, &["--is-bare-repository", "--git-dir"]).await?;
    let [is_bare, git_dir] = output.as_slice() else {
        return Err(unexpected(&output));
    };
    match is_bare.as_str() {
        "true" => Ok(RepositoryLayout::Bare {
            git_dir: native_path(git_dir),
        }),
        "false" => Err(GitError::WithoutWorkTree {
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
