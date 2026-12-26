//! Aggiunta e rimozione di cartelle di lavoro collegate allo stesso repository.

use std::ffi::OsString;
use std::path::Path;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::ChangingGit;
use crate::switching::Destination;

const COMMAND: &str = "worktree";

/// Crea una cartella di lavoro su un branch o un commit. `folder` è un percorso completo, che ancora non
/// esiste o porta a una cartella vuota.
pub async fn add_work_tree(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    folder: &Path,
    destination: Destination<'_>,
) -> Result<(), GitError> {
    let (options, start) = match destination {
        Destination::Branch(name) | Destination::Moved { name, .. } => (vec![], name.to_string()),
        Destination::Commit(commit) => (vec!["--detach"], commit.to_string()),
        Destination::NewBranch { name, start } => {
            (vec!["--no-track", "-b", name.as_str()], start.to_string())
        }
        Destination::Tracking { name, upstream } => {
            (vec!["--track", "-b", name.as_str()], upstream.to_owned())
        }
    };
    let arguments = ["add"].into_iter().chain(options).map(OsString::from);
    let arguments = arguments.chain([folder.into(), start.clone().into()]);
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    if answer.exit_code == Some(0) {
        return Ok(());
    }
    let says = |text: &str| answer.stderr.contains(text);
    Err(
        if says("already checked out at") || says("already used by worktree") {
            GitError::BranchInUse { name: start }
        } else if says("a branch named") || says("cannot create") {
            GitError::NameTaken {
                name: destination.to_string(),
            }
        } else if says("already exists") {
            GitError::FolderNotEmpty {
                folder: folder.to_owned(),
            }
        } else {
            answer.into_failure(COMMAND)
        },
    )
}

/// Elimina una cartella di lavoro. Git si rifiuta se contiene modifiche.
pub async fn remove_work_tree(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    folder: &Path,
) -> Result<(), GitError> {
    let arguments = [OsString::from("remove"), folder.into()];
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    if answer.exit_code == Some(0) {
        Ok(())
    } else if answer
        .stderr
        .contains("contains modified or untracked files")
    {
        let folder = folder.to_owned();
        Err(GitError::WorkTreeHasChanges { folder })
    } else {
        Err(answer.into_failure(COMMAND))
    }
}
