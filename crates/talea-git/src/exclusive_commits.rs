//! Commit che si trovano da una parte sola.

use talea_core::{AnyBranch, CommitId, CommitSummary, MissingCommits, RepositoryLayout};

use crate::error::GitError;
use crate::known_references::KnownReferences;
use crate::runner::Git;
use crate::work_file::folded;

/// Chi deve decidere non ne legge di più.
const MOST_LISTED: usize = 50;

/// Oltre, confrontare le modifiche una per una farebbe aspettare troppo: allora si guarda solo se i commit sono gli
/// stessi.
const MOST_COMPARED: u64 = 500;

/// Posti in cui Talea legge ciò che ha scaricato: spariscono subito dopo, e non sono un modo di ritrovare un commit.
pub(crate) const OWN_PLACES: &str = "--exclude=refs/talea/*";

/// Che cosa contiene `commit`, e manca nel branch locale. Non conta ciò che il branch contiene in un altro commit con
/// la stessa modifica, come dopo un rebase.
pub async fn read_missing_from(
    git: &Git,
    repository: &RepositoryLayout,
    branch: &str,
    commit: CommitId,
) -> Result<MissingCommits, GitError> {
    let sides = format!("refs/heads/{branch}...{commit}");
    let apart = count_commits(git, repository, &[&sides]).await?;
    let same = (apart <= MOST_COMPARED).then_some("--cherry-pick");
    let series: Vec<_> = same.into_iter().chain(["--right-only", &sides]).collect();
    read(git, repository, &series).await
}

/// Commit che `commit` porta in più rispetto a `base`.
pub async fn read_added_since(
    git: &Git,
    repository: &RepositoryLayout,
    base: CommitId,
    commit: CommitId,
) -> Result<MissingCommits, GitError> {
    read(git, repository, &[&format!("{base}..{commit}")]).await
}

/// Commit di un branch remoto, che si trova a `commit`, che non si raggiungono da nessun'altra parte. Il commit si
/// indica perché cercando il nome il disco può trovare un altro branch. E nell'elenco di git il suo nome può essere
/// scritto con altre lettere: senza escludere anche quello, il branch troverebbe sé stesso.
pub async fn read_only_in(
    git: &Git,
    repository: &RepositoryLayout,
    (remote, branch): (&str, &AnyBranch),
    commit: CommitId,
) -> Result<MissingCommits, GitError> {
    let (branch, commit) = (branch.full_name(), commit.to_string());
    let listed = KnownReferences::read(git, repository, &["refs/"]).await?;
    let same = listed.all().map(|(name, _)| name);
    let same = same.filter(|name| folded(name) == folded(&branch));
    // Porta a uno degli altri: può essere proprio questo.
    let head = format!("refs/remotes/{remote}/HEAD");
    let own = same.chain([branch.as_str(), &head, "refs/stash"]);
    let own: Vec<_> = own.map(|name| format!("--exclude={name}")).collect();
    let series: Vec<_> = [commit.as_str(), "--not"]
        .into_iter()
        .chain(own.iter().map(String::as_str))
        .chain([OWN_PLACES, "--all"])
        .collect();
    read(git, repository, &series).await
}

async fn read(
    git: &Git,
    repository: &RepositoryLayout,
    series: &[&str],
) -> Result<MissingCommits, GitError> {
    let commits = list_commits(git, repository, series).await?;
    let total = if commits.len() < MOST_LISTED {
        u64::try_from(commits.len()).unwrap_or(u64::MAX)
    } else {
        count_commits(git, repository, series).await?
    };
    Ok(MissingCommits { commits, total })
}

/// I più recenti fra i commit che indica `series`, dal primo.
pub(crate) async fn list_commits(
    git: &Git,
    repository: &RepositoryLayout,
    series: &[&str],
) -> Result<Vec<CommitSummary>, GitError> {
    const COMMAND: &str = "log";
    let most = format!("--max-count={MOST_LISTED}");
    let options = [
        most.as_str(),
        "--no-show-signature",
        "-z",
        "--format=%H%n%an%n%s",
    ];
    let arguments = options.iter().chain(series).chain(&["--"]);
    let output = git.reading(repository, COMMAND, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let commits = output.split_terminator('\0').map(summary_in);
    commits
        .collect::<Option<_>>()
        .ok_or_else(|| GitError::InvalidOutput {
            command: COMMAND,
            reason: "unexpected commit".to_owned(),
        })
}

fn summary_in(text: &str) -> Option<CommitSummary> {
    let mut lines = text.splitn(3, '\n');
    let commit = lines.next().and_then(CommitId::parse)?;
    let (author, subject) = (lines.next()?.to_owned(), lines.next()?.to_owned());
    Some(CommitSummary {
        commit,
        author,
        subject,
    })
}

/// Quanti sono i commit che indica `series`.
pub(crate) async fn count_commits(
    git: &Git,
    repository: &RepositoryLayout,
    series: &[&str],
) -> Result<u64, GitError> {
    const COMMAND: &str = "rev-list";
    let arguments = ["--count"].iter().chain(series).chain(&["--"]);
    let output = git.reading(repository, COMMAND, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let count = output.trim_end().parse();
    count.map_err(|_| GitError::InvalidOutput {
        command: COMMAND,
        reason: format!("unexpected answer {output:?}"),
    })
}
