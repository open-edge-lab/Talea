//! Commit che nel repository ci sono già, anche se nessun branch ci porta.

use talea_core::{CommitId, RepositoryLayout};

use crate::error::GitError;
use crate::runner::Git;

const COMMAND: &str = "cat-file";

/// Fra i commit indicati, quelli che mancano.
pub async fn read_absent(
    git: &Git,
    repository: &RepositoryLayout,
    commits: &[CommitId],
) -> Result<Vec<CommitId>, GitError> {
    let wanted: Vec<_> = commits.iter().map(ToString::to_string).collect();
    let reading = git.reading(repository, COMMAND, ["--batch-check"]);
    let output = reading.about(wanted.join("\n").into_bytes()).output();
    let output = output.await?;
    let output = String::from_utf8_lossy(&output);
    // Per ognuno `<identificatore> commit <dimensione>`, oppure `<identificatore> missing`.
    let known: Vec<_> = output
        .lines()
        .filter_map(|line| line.split_once(" commit "))
        .filter_map(|(id, _)| CommitId::parse(id))
        .collect();
    let absent = commits.iter().filter(|commit| !known.contains(commit));
    Ok(absent.copied().collect())
}
