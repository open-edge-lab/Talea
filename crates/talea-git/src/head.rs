//! Dove si trova la cartella di lavoro, e come riportarla indietro.

use talea_core::{CommitId, Head, RepositoryLayout};

use crate::error::GitError;
use crate::runner::{ChangingGit, Git};

const BRANCH: &str = "refs/heads/";
const COMMAND: &str = "rev-parse";

pub async fn read_head(git: &Git, repository: &RepositoryLayout) -> Result<Head, GitError> {
    // Una sola chiamata: il commit, poi il nome completo del branch.
    let arguments = ["HEAD", "--symbolic-full-name", "HEAD"];
    let output = match git.reading(repository, COMMAND, arguments).output().await {
        // Un branch senza commit non ha nulla da indicare.
        Err(GitError::Failed { .. }) => return read_unborn(git, repository).await,
        output => output?,
    };
    let output = String::from_utf8_lossy(&output);
    let unexpected = || GitError::InvalidOutput {
        command: COMMAND,
        reason: format!("unexpected answer {output:?}"),
    };
    let mut lines = output.lines();
    let commit = lines.next().and_then(CommitId::parse);
    let commit = commit.ok_or_else(unexpected)?;
    let name = lines.next().ok_or_else(unexpected)?;
    Ok(match name.strip_prefix(BRANCH) {
        Some(name) => Head::Branch {
            name: name.to_owned(),
            commit,
        },
        None => Head::Detached { commit },
    })
}

async fn read_unborn(git: &Git, repository: &RepositoryLayout) -> Result<Head, GitError> {
    let output = git
        .reading(repository, "symbolic-ref", ["HEAD"])
        .output()
        .await?;
    let name = String::from_utf8_lossy(&output).trim_end().to_owned();
    let name = name.strip_prefix(BRANCH).unwrap_or(&name).to_owned();
    Ok(Head::Unborn { name })
}

/// Riporta il branch corrente da `from` a `to`, senza toccare stage e file. Senza `to` torna un branch
/// che non ha ancora commit.
///
/// Se nel frattempo si è spostato non cambia nulla.
pub async fn move_head(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    from: &Head,
    to: Option<CommitId>,
) -> Result<(), GitError> {
    let current = read_head(git.reader(), repository).await?;
    let known = from.commit().filter(|_| current == *from);
    let Some(known) = known else {
        return Err(GitError::Outdated {
            reason: format!("the current commit was {from:?} and now is {current:?}"),
        });
    };
    let known = known.to_string();
    let reason = ["-m", "talea: undo"].map(str::to_owned);
    let arguments = match to {
        Some(to) => vec!["HEAD".to_owned(), to.to_string(), known],
        None => vec!["-d".to_owned(), "HEAD".to_owned(), known],
    };
    git.change(
        repository,
        "update-ref",
        reason.into_iter().chain(arguments),
    )
    .run()
    .await
    .map(drop)
}
