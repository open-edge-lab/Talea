//! Riconoscimento del repository a cui appartiene una cartella.

use std::path::{Path, PathBuf};

use talea_core::{Repository, RepositoryLayout};

use crate::error::GitError;
use crate::runner::Git;

const COMMAND: &str = "rev-parse";

/// Trova il repository che contiene `directory`, anche partendo da una sua sottocartella.
pub async fn discover_repository(git: &Git, directory: &Path) -> Result<Repository, GitError> {
    let output = rev_parse(
        git,
        directory,
        &["--is-bare-repository", "--git-dir", "--git-common-dir"],
    )
    .await?;
    let [is_bare, git_dir, common_dir] = output.as_slice() else {
        return Err(unexpected(&output));
    };
    let layout = match is_bare.as_str() {
        "true" => RepositoryLayout::Bare {
            git_dir: native_path(git_dir),
        },
        "false" => RepositoryLayout::WorkTree {
            work_tree: find_work_tree(git, directory).await?,
            git_dir: native_path(git_dir),
            common_dir: native_path(common_dir),
        },
        _ => return Err(unexpected(&output)),
    };
    Ok(Repository::new(layout))
}

async fn find_work_tree(git: &Git, directory: &Path) -> Result<PathBuf, GitError> {
    let output = rev_parse(git, directory, &["--show-toplevel"]).await?;
    let [work_tree] = output.as_slice() else {
        return Err(unexpected(&output));
    };
    Ok(native_path(work_tree))
}

async fn rev_parse(
    git: &Git,
    directory: &Path,
    questions: &[&str],
) -> Result<Vec<String>, GitError> {
    let arguments = ["--path-format=absolute"].iter().chain(questions);
    let output = git
        .read(directory, COMMAND, arguments)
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
