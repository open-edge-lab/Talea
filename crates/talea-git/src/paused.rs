//! Operazioni ferme a metà, riconosciute dai file che git lascia fra i suoi dati.

use std::path::Path;

use talea_core::{CommitId, Head, PausedOperation, RepositoryLayout};
use tokio::io::AsyncReadExt;

use crate::error::GitError;
use crate::runner::Git;

/// Più di così non serve per capire a che punto si è.
const LONGEST_FILE_BYTES: u64 = 64 * 1024;

pub async fn read_paused(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<PausedOperation>, GitError> {
    let folder = repository.git_dir();
    if let Some(rebase) = read_rebase(folder).await {
        return Ok(Some(rebase));
    }
    if let Some(commit) = read_commit(folder, "MERGE_HEAD").await {
        let message = read(folder, "MERGE_MSG").await;
        let from = message.as_deref().and_then(first_quoted);
        return Ok(Some(PausedOperation::Merge { from, commit }));
    }
    if let Some(commit) = read_special(git, repository, "CHERRY_PICK_HEAD").await? {
        let commit = Some(commit);
        return Ok(Some(PausedOperation::CherryPick { commit }));
    }
    if let Some(commit) = read_special(git, repository, "REVERT_HEAD").await? {
        let commit = Some(commit);
        return Ok(Some(PausedOperation::Revert { commit }));
    }
    // Di una serie di commit quello in conflitto è già stato concluso, ma ne restano altri.
    let left = read(folder, "sequencer/todo").await;
    Ok(match left.as_deref().and_then(first_word) {
        Some("pick" | "p") => Some(PausedOperation::CherryPick { commit: None }),
        Some("revert") => Some(PausedOperation::Revert { commit: None }),
        _ => None,
    })
}

/// Dove si era prima dell'operazione in pausa, se git lo ricorda. `head` è dove ci si trova ora.
pub async fn read_start(
    repository: &RepositoryLayout,
    paused: &PausedOperation,
    head: &Head,
) -> Option<Head> {
    let folder = repository.git_dir();
    match paused {
        // Il branch si sposta solo alla fine.
        PausedOperation::Merge { .. } => Some(head.clone()),
        PausedOperation::Rebase { branch, .. } => {
            let mut start = None;
            for place in ["rebase-merge/orig-head", "rebase-apply/orig-head"] {
                start = start.or(read_commit(folder, place).await);
            }
            let commit = start?;
            Some(match branch.clone() {
                Some(name) => Head::Branch { name, commit },
                None => Head::Detached { commit },
            })
        }
        PausedOperation::CherryPick { .. } | PausedOperation::Revert { .. } => {
            // C'è solo se i commit da applicare erano più di uno.
            let start = read_commit(folder, "sequencer/head").await;
            Some(match (start, head) {
                (Some(commit), Head::Branch { name, .. }) => Head::Branch {
                    name: name.clone(),
                    commit,
                },
                (Some(commit), _) => Head::Detached { commit },
                (None, head) => head.clone(),
            })
        }
        PausedOperation::ApplyPatches => None,
    }
}

async fn read_rebase(folder: &Path) -> Option<PausedOperation> {
    let (folder, step, total) = if is_folder(&folder.join("rebase-merge")).await {
        (folder.join("rebase-merge"), "msgnum", "end")
    } else if is_folder(&folder.join("rebase-apply")).await {
        let folder = folder.join("rebase-apply");
        if read(&folder, "applying").await.is_some() {
            return Some(PausedOperation::ApplyPatches);
        }
        (folder, "next", "last")
    } else {
        return None;
    };
    let number = |text: Option<String>| text.and_then(|text| text.trim().parse().ok());
    let branch = read(&folder, "head-name").await.unwrap_or_default();
    Some(PausedOperation::Rebase {
        branch: branch
            .trim_end()
            .strip_prefix("refs/heads/")
            .map(str::to_owned),
        onto: read_commit(&folder, "onto").await?,
        step: number(read(&folder, step).await).unwrap_or(1),
        total: number(read(&folder, total).await).unwrap_or(1),
    })
}

/// Commit indicato da un riferimento speciale. Di solito è un file; con il formato `reftable` lo sa
/// solo git, e per non chiederglielo a ogni lettura si guarda prima se c'è qualcosa in corso.
async fn read_special(
    git: &Git,
    repository: &RepositoryLayout,
    name: &str,
) -> Result<Option<CommitId>, GitError> {
    let folder = repository.git_dir();
    if let Some(commit) = read_commit(folder, name).await {
        return Ok(Some(commit));
    }
    let is_table = is_folder(&repository.common_dir().join("reftable")).await;
    if !is_table || read(folder, "MERGE_MSG").await.is_none() {
        return Ok(None);
    }
    let arguments = ["--verify", "--quiet", name];
    match git
        .reading(repository, "rev-parse", arguments)
        .output()
        .await
    {
        Ok(output) => Ok(CommitId::parse(String::from_utf8_lossy(&output).trim_end())),
        // Con `--quiet` è la risposta prevista quando non esiste.
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => Ok(None),
        Err(error) => Err(error),
    }
}

async fn read_commit(folder: &Path, name: &str) -> Option<CommitId> {
    // Un merge di più branch insieme ne scrive uno per riga.
    let text = read(folder, name).await?;
    CommitId::parse(text.lines().next()?.trim())
}

/// Contenuto di un file fra i dati di git, se esiste.
async fn read(folder: &Path, name: &str) -> Option<String> {
    let file = tokio::fs::File::open(folder.join(name)).await.ok()?;
    let mut content = Vec::new();
    let mut limited = file.take(LONGEST_FILE_BYTES);
    limited.read_to_end(&mut content).await.ok()?;
    Some(String::from_utf8_lossy(&content).into_owned())
}

async fn is_folder(path: &Path) -> bool {
    let kind = tokio::fs::metadata(path).await;
    kind.is_ok_and(|kind| kind.is_dir())
}

/// `Merge branch 'topic' into main` diventa `topic`.
fn first_quoted(message: &str) -> Option<String> {
    let (_, rest) = message.lines().next()?.split_once('\'')?;
    let (name, _) = rest.split_once('\'')?;
    (!name.is_empty()).then(|| name.to_owned())
}

fn first_word(text: &str) -> Option<&str> {
    text.split_whitespace().next()
}
