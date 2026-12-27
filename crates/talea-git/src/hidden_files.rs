//! File di cui l'utente ha nascosto le modifiche a git.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::Git;

/// File di cui si è chiesto a git di non guardare le modifiche, con `git update-index --assume-unchanged` o
/// `--skip-worktree`. Con uno sparse checkout sono anche quelli che non ci sono.
pub async fn read_hidden(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<String>, GitError> {
    let output = git
        .reading(repository, "ls-files", ["-v", "-z"])
        .output()
        .await?;
    let output = String::from_utf8_lossy(&output);
    // Per ogni file una lettera, minuscola per i primi e `S` per i secondi, uno spazio e il nome.
    let hidden = output.split_terminator('\0').filter_map(|line| {
        let (tag, path) = line.split_once(' ')?;
        let is_hidden = tag == "S" || tag.starts_with(|tag: char| tag.is_ascii_lowercase());
        is_hidden.then(|| path.to_owned())
    });
    Ok(hidden.collect())
}
