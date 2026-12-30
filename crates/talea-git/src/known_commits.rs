//! Commit che nel repository ci sono già, anche se nessun branch ci porta.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

use crate::error::GitError;
use crate::object_id::ObjectId;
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

/// Fra i commit indicati, quelli che ci sono già.
pub(crate) async fn read_present(
    git: &Git,
    repository: &RepositoryLayout,
    commits: &BTreeSet<ObjectId>,
) -> Result<BTreeSet<ObjectId>, GitError> {
    let options = [
        "--no-walk=unsorted",
        "--ignore-missing",
        // In un clone parziale git andrebbe a cercare uno per uno quelli che mancano.
        "--missing=allow-any",
    ];
    let wanted = commits.iter().map(ToString::to_string).collect();
    list(git, repository, &options, wanted).await
}

/// I commit che portano in più questi rispetto agli altri.
pub(crate) async fn read_arrived(
    git: &Git,
    repository: &RepositoryLayout,
    commits: &BTreeSet<ObjectId>,
    others: impl Iterator<Item = ObjectId>,
) -> Result<BTreeSet<ObjectId>, GitError> {
    let wanted = commits.iter().map(ToString::to_string);
    let known = others.map(|other| format!("^{other}"));
    let commits = wanted.chain(known).collect();
    list(git, repository, &["--ignore-missing"], commits).await
}

/// Fra i commit indicati, quelli che non si raggiungono da nessuno degli altri.
pub(crate) async fn read_unreachable(
    git: &Git,
    repository: &RepositoryLayout,
    commits: &BTreeSet<ObjectId>,
    others: impl Iterator<Item = ObjectId>,
) -> Result<BTreeSet<ObjectId>, GitError> {
    let wanted = commits.iter().map(ToString::to_string);
    let known = others.map(|other| format!("^{other}"));
    let mut found = list(git, repository, &[], wanted.chain(known).collect()).await?;
    // Fra loro ci sono anche i commit che li precedono.
    found.retain(|commit| commits.contains(commit));
    Ok(found)
}

async fn list(
    git: &Git,
    repository: &RepositoryLayout,
    options: &[&str],
    commits: Vec<String>,
) -> Result<BTreeSet<ObjectId>, GitError> {
    const LARGEST_BYTES: u64 = 256 * 1024 * 1024;
    let arguments = options.iter().chain(&["--stdin"]);
    let reading = git.reading(repository, "rev-list", arguments);
    let reading = reading.about(commits.join("\n").into_bytes());
    let output = reading.up_to(LARGEST_BYTES).output().await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.lines().filter_map(ObjectId::parse).collect())
}
