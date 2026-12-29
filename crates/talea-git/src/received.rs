//! Che cosa è arrivato da un remoto, rispetto al branch corrente.

use talea_core::{CommitId, CommitSummary, RepositoryLayout};

use crate::error::GitError;
use crate::exclusive_commits::{count_commits, list_commits};
use crate::merge::read_merge_bases;
use crate::runner::Git;

/// Differenza fra il branch corrente e quello che segue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Received {
    /// Commit che qui mancano.
    pub new: u64,
    /// Commit che nel remoto mancano: dell'utente, o tolti dal remoto.
    pub own: u64,
    /// Punto da cui partono i commit dell'utente, se da lì il remoto è tornato indietro: qualcuno ha riscritto la
    /// storia del branch.
    pub rewritten: Option<Rewritten>,
    /// Gli ultimi commit in comune: di solito uno.
    pub bases: Vec<CommitId>,
}

/// Commit che si erano già ricevuti, e che nel remoto non ci sono più.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewritten {
    /// L'ultimo di loro. Quelli dopo sono dell'utente.
    pub last: CommitId,
    /// Quanti sono quelli dell'utente.
    pub own: u64,
    /// Dal più recente.
    pub withdrawn: Vec<CommitSummary>,
}

/// `commit` è dove si trova adesso il branch seguito, e `tracking` il riferimento che lo ricorda.
pub async fn read_received(
    git: &Git,
    repository: &RepositoryLayout,
    tracking: &str,
    commit: CommitId,
) -> Result<Received, GitError> {
    let sides = format!("HEAD...{commit}");
    let sides = ["--left-right", &sides];
    let (counts, bases, fork) = tokio::join!(
        count(git, repository, &sides),
        read_merge_bases(git, repository, commit),
        read_fork_point(git, repository, tracking),
    );
    let (counts, bases) = (counts?, bases?);
    let [own, new] = counts.as_slice() else {
        return Err(unexpected_counts(&counts));
    };
    let rewritten = match fork? {
        Some(last) if *own > 0 && !bases.contains(&last) => {
            read_rewritten(git, repository, last, commit).await?
        }
        _ => None,
    };
    Ok(Received {
        new: *new,
        own: *own,
        rewritten,
        bases,
    })
}

async fn read_rewritten(
    git: &Git,
    repository: &RepositoryLayout,
    last: CommitId,
    commit: CommitId,
) -> Result<Option<Rewritten>, GitError> {
    let series = format!("{commit}..{last}");
    let after = format!("{last}..HEAD");
    let (series, after) = ([series.as_str()], [after.as_str()]);
    let (withdrawn, own) = tokio::try_join!(
        list_commits(git, repository, &series),
        count_commits(git, repository, &after),
    )?;
    let rewritten = Rewritten {
        last,
        own,
        withdrawn,
    };
    Ok((!rewritten.withdrawn.is_empty()).then_some(rewritten))
}

const COUNT: &str = "rev-list";

/// Quanti commit ci sono in una serie, o ai due lati di `...`.
async fn count(
    git: &Git,
    repository: &RepositoryLayout,
    series: &[&str],
) -> Result<Vec<u64>, GitError> {
    let arguments = ["--count"].iter().chain(series).chain(&["--"]);
    let output = git.reading(repository, COUNT, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let numbers = output.split_whitespace().map(str::parse);
    let numbers: Result<Vec<_>, _> = numbers.collect();
    numbers.map_err(|_| GitError::InvalidOutput {
        command: COUNT,
        reason: format!("unexpected counts {output:?}"),
    })
}

fn unexpected_counts(counts: &[u64]) -> GitError {
    GitError::InvalidOutput {
        command: COUNT,
        reason: format!("unexpected counts {counts:?}"),
    }
}

/// Punto in cui il branch corrente si è separato da quello seguito, anche se questo da allora è stato riscritto: git
/// ricorda dove si è trovato. Niente se non se ne ricorda.
async fn read_fork_point(
    git: &Git,
    repository: &RepositoryLayout,
    tracking: &str,
) -> Result<Option<CommitId>, GitError> {
    let arguments = ["--fork-point", tracking, "HEAD"];
    let reading = git.reading(repository, "merge-base", arguments);
    match reading.output().await {
        Ok(output) => Ok(CommitId::parse(String::from_utf8_lossy(&output).trim())),
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => Ok(None),
        Err(error) => Err(error),
    }
}
