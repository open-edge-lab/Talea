//! Nomi dei file cambiati: fra due commit, o da una serie di commit.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

use crate::commit::COMPARE;
use crate::error::GitError;
use crate::head::read_head;
use crate::runner::Git;
use crate::staged_file::SUBMODULE;

/// Differenze fra due commit, divise per ciò che comportano sul disco.
#[derive(Debug, Default)]
pub(crate) struct Comparison {
    pub added: BTreeSet<String>,
    pub changed: BTreeSet<String>,
    pub removed: BTreeSet<String>,
    /// Submodule aggiunti o passati a un altro commit. I loro file li cambia solo chi ci entra.
    pub submodules: BTreeSet<String>,
}

impl Comparison {
    /// File da scrivere o da togliere.
    pub fn into_names(self) -> BTreeSet<String> {
        let names = self.added.into_iter().chain(self.changed);
        names.chain(self.removed).collect()
    }

    /// Anche i submodule.
    pub fn into_all_names(mut self) -> BTreeSet<String> {
        let submodules = std::mem::take(&mut self.submodules);
        let mut names = self.into_names();
        names.extend(submodules);
        names
    }
}

/// Nomi dei file diversi fra due commit.
pub async fn read_difference(
    git: &Git,
    repository: &RepositoryLayout,
    from: CommitId,
    to: CommitId,
) -> Result<BTreeSet<String>, GitError> {
    let comparison = compare(git, repository, &from.to_string(), &to.to_string()).await?;
    Ok(comparison.into_names())
}

/// Nomi di tutti i file di un commit.
pub(crate) async fn read_all(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &str,
) -> Result<BTreeSet<String>, GitError> {
    let arguments = ["-r", "-z", "--name-only", commit, "--"];
    let output = git.reading(repository, "ls-tree", arguments);
    let output = output.output().await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}

pub(crate) async fn compare(
    git: &Git,
    repository: &RepositoryLayout,
    from: &str,
    to: &str,
) -> Result<Comparison, GitError> {
    let arguments = ["-r", "--raw", "-z", "--no-renames", from, to, "--"];
    let output = git.reading(repository, COMPARE, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let mut fields = output.split_terminator('\0');
    let mut comparison = Comparison::default();
    // Per ogni file `:<modo> <modo> <prima> <dopo> <stato>`, poi il nome.
    while let (Some(description), Some(name)) = (fields.next(), fields.next()) {
        let is_submodule = description.split(' ').nth(1) == Some(SUBMODULE);
        let name = name.to_owned();
        match description.chars().next_back() {
            Some('D') => comparison.removed.insert(name),
            _ if is_submodule => comparison.submodules.insert(name),
            Some('A') => comparison.added.insert(name),
            _ => comparison.changed.insert(name),
        };
    }
    Ok(comparison)
}

/// File scritti, uno alla volta, dai commit del branch corrente che si riapplicano su `onto`.
pub(crate) async fn read_replayed(
    git: &Git,
    repository: &RepositoryLayout,
    onto: &str,
) -> Result<BTreeSet<String>, GitError> {
    let range = format!("{onto}..HEAD");
    let arguments = ["--no-merges", &range, "--"];
    let reading = git.reading(repository, "rev-list", arguments);
    let commits = reading.output().await?;
    let commits = String::from_utf8_lossy(&commits);
    let commits = commits.lines().map(str::to_owned);
    compare_many(git, repository, commits, "--diff-filter=AMT").await
}

/// File scritti da alcuni commit. Di un'unione contano le differenze da ognuno dei suoi genitori.
pub(crate) async fn read_written(
    git: &Git,
    repository: &RepositoryLayout,
    commits: &[CommitId],
) -> Result<BTreeSet<String>, GitError> {
    let commits = commits.iter().map(ToString::to_string);
    compare_many(git, repository, commits, "--diff-filter=AMT").await
}

/// Nomi che esistono solo nell'ultimo commit, o solo in uno di quelli indicati.
pub(crate) async fn read_one_sided(
    git: &Git,
    repository: &RepositoryLayout,
    commits: &[CommitId],
) -> Result<BTreeSet<String>, GitError> {
    let Some(head) = read_head(git, repository).await?.commit() else {
        return Ok(BTreeSet::new());
    };
    // Con due commit sulla stessa riga git confronta il primo con il secondo, invece che con i suoi genitori.
    let pairs = commits.iter().map(|commit| format!("{commit} {head}"));
    compare_many(git, repository, pairs, "--diff-filter=AD").await
}

async fn compare_many(
    git: &Git,
    repository: &RepositoryLayout,
    commits: impl Iterator<Item = String>,
    filter: &str,
) -> Result<BTreeSet<String>, GitError> {
    // Anche l'ultima riga deve finire con un a capo: se no git la ignora, senza dire nulla.
    let input: String = commits.map(|commit| commit + "\n").collect();
    if input.is_empty() {
        return Ok(BTreeSet::new());
    }
    let options = [
        "--stdin",
        "-r",
        "-m",
        "--root",
        "--no-commit-id",
        "--name-only",
        "--no-renames",
        filter,
        "-z",
    ];
    let reading = git.reading(repository, COMPARE, options);
    let output = reading.about(input.into_bytes()).output().await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}
