//! Lettura di un singolo commit.

use talea_core::{CommitDetails, CommitId, FileChange, LineCount, RepositoryLayout, Signature};

use crate::changes::{parse_line_counts, parse_raw_changes};
use crate::error::GitError;
use crate::runner::Git;

const SHOW: &str = "rev-list";
pub(crate) const COMPARE: &str = "diff-tree";

/// Opzioni con cui si guarda ciò che un commit ha cambiato: il primo si confronta con il nulla, un
/// merge con il suo primo genitore.
pub(crate) const COMMIT_CHANGES: &[&str] = &[
    "-r",
    "--root",
    "--no-commit-id",
    "--find-renames",
    "--diff-merges=first-parent",
    "--no-textconv",
    "--no-ext-diff",
];

pub async fn read_commit(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<CommitDetails, GitError> {
    let commit = commit.to_string();
    let arguments = [
        "--no-commit-header",
        "--max-count=1",
        "--format=%P%x00%s%x00%an%x00%ae%x00%at%x00%cn%x00%ce%x00%ct%x00%b",
        &commit,
    ];
    let output = git.read(repository, SHOW, arguments).await?;
    let output = String::from_utf8_lossy(&output);
    parse_commit(&commit, &output).ok_or_else(|| GitError::InvalidOutput {
        command: SHOW,
        reason: format!("unexpected description of {commit}"),
    })
}

fn parse_commit(id: &str, output: &str) -> Option<CommitDetails> {
    let mut fields = output.splitn(9, '\0');
    let parents = fields.next()?.split_whitespace().map(CommitId::parse);
    let parents = parents.collect::<Option<_>>()?;
    let subject = fields.next()?.to_owned();
    let mut signature = || {
        Some(Signature {
            name: fields.next()?.to_owned(),
            email: fields.next()?.to_owned(),
            at: fields.next()?.parse().ok()?,
        })
    };
    Some(CommitDetails {
        id: CommitId::parse(id)?,
        parents,
        subject,
        author: signature()?,
        committer: signature()?,
        body: fields.next()?.trim_end().to_owned(),
    })
}

/// File cambiati da un commit.
pub async fn read_commit_files(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<Vec<FileChange>, GitError> {
    let output = compare(git, repository, commit, "--raw").await?;
    parse_raw_changes(COMPARE, &output)
}

/// Righe cambiate in ogni file di un commit. Richiede il contenuto dei file, quindi è più lento.
pub async fn read_commit_line_counts(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<Vec<LineCount>, GitError> {
    let output = compare(git, repository, commit, "--numstat").await?;
    parse_line_counts(COMPARE, &output)
}

async fn compare(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    format: &str,
) -> Result<Vec<u8>, GitError> {
    let commit = commit.to_string();
    let arguments = [format, "-z"].into_iter().chain([commit.as_str()]);
    let arguments = COMMIT_CHANGES.iter().copied().chain(arguments);
    git.read(repository, COMPARE, arguments).await
}
