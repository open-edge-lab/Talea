//! Lettura di un singolo commit.

use talea_core::{CommitDetails, CommitId, FileChange, LineCount, RepositoryLayout, Signature};

use crate::changes::{parse_line_counts, parse_raw_changes};
use crate::error::GitError;
use crate::runner::Git;
use crate::text::{parse_time, shorten};

/// Un messaggio più lungo non lo ha scritto una persona: se ne mostra solo l'inizio.
const LONGEST_MESSAGE: usize = 100_000;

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
    let id = commit.to_string();
    let arguments = [
        "--no-commit-header",
        "--max-count=1",
        "--format=%P%x00%s%x00%an%x00%ae%x00%at%x00%cn%x00%ce%x00%ct%x00%b",
        &id,
    ];
    let output = git.reading(repository, SHOW, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    parse_commit(commit, &output).ok_or_else(|| GitError::InvalidOutput {
        command: SHOW,
        reason: format!("unexpected description of {id}"),
    })
}

fn parse_commit(id: CommitId, output: &str) -> Option<CommitDetails> {
    let mut fields = output.splitn(9, '\0');
    let parents = fields.next()?.split_whitespace().map(CommitId::parse);
    let parents = parents.collect::<Option<_>>()?;
    let mut subject = fields.next()?.to_owned();
    shorten(&mut subject, LONGEST_MESSAGE);
    let mut signature = || {
        Some(Signature {
            name: fields.next()?.to_owned(),
            email: fields.next()?.to_owned(),
            at: parse_time(fields.next()?),
        })
    };
    let (author, committer) = (signature()?, signature()?);
    let mut body = fields.next()?.trim_end().to_owned();
    shorten(&mut body, LONGEST_MESSAGE);
    Some(CommitDetails {
        id,
        parents,
        subject,
        author,
        committer,
        body,
    })
}

/// File cambiati da un commit rispetto al precedente, o a `since` se c'è.
pub async fn read_commit_files(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    since: Option<CommitId>,
) -> Result<Vec<FileChange>, GitError> {
    let output = compare(git, repository, commit, since, "--raw").await?;
    parse_raw_changes(COMPARE, &output)
}

/// Righe cambiate in ogni file di un commit. Richiede il contenuto dei file, quindi è più lento.
pub async fn read_commit_line_counts(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    since: Option<CommitId>,
) -> Result<Vec<LineCount>, GitError> {
    let output = compare(git, repository, commit, since, "--numstat").await?;
    parse_line_counts(COMPARE, &output)
}

/// Che cosa si confronta: due commit, o uno solo con ciò che lo precede.
pub(crate) fn ends(commit: CommitId, since: Option<CommitId>) -> impl Iterator<Item = String> {
    since.into_iter().chain([commit]).map(|it| it.to_string())
}

async fn compare(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    since: Option<CommitId>,
    format: &str,
) -> Result<Vec<u8>, GitError> {
    let options = COMMIT_CHANGES.iter().copied().chain([format, "-z"]);
    let arguments = options.map(str::to_owned).chain(ends(commit, since));
    git.reading(repository, COMPARE, arguments)
        .of_commit(commit)
        .output()
        .await
}
