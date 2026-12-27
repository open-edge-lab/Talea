//! Creazione, nome ed eliminazione dei branch.

use talea_core::{CommitId, ReferenceName, RepositoryLayout};

use crate::error::GitError;
use crate::runner::{Answer, ChangingGit, Git};

const COMMAND: &str = "branch";

pub async fn create_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
    start: CommitId,
) -> Result<(), GitError> {
    let arguments = ["--no-track", name.as_str(), &start.to_string()].map(str::to_owned);
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    explain(answer, name)
}

/// Insieme al nome cambia quello delle sue impostazioni.
pub async fn rename_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
    new_name: &ReferenceName,
) -> Result<(), GitError> {
    let arguments = ["--move", name.as_str(), new_name.as_str()].map(str::to_owned);
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    explain(answer, new_name)
}

/// Elimina il branch e le sue impostazioni, anche se i suoi commit non stanno altrove.
pub async fn delete_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
) -> Result<(), GitError> {
    let arguments = ["-D", name.as_str()].map(str::to_owned);
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    explain(answer, name)
}

fn explain(answer: Answer, name: &ReferenceName) -> Result<(), GitError> {
    let name = name.to_string();
    if answer.exit_code == Some(0) {
        Ok(())
    } else if answer.is_name_taken() {
        Err(GitError::NameTaken { name })
    } else if answer.stderr.contains("checked out at") || answer.stderr.contains("used by worktree")
    {
        Err(GitError::BranchInUse { name })
    } else {
        Err(answer.into_failure(COMMAND))
    }
}

/// Quanti commit sparirebbero dalla storia con quel branch, perché nessun altro riferimento ci arriva.
pub async fn count_only_in_branch(
    git: &Git,
    repository: &RepositoryLayout,
    name: &ReferenceName,
) -> Result<u64, GitError> {
    let branch = format!("refs/heads/{name}");
    let arguments = [
        "--count",
        &branch,
        "--not",
        &format!("--exclude={branch}"),
        // Uno stash non è un posto in cui cercare dei commit.
        "--exclude=refs/stash",
        "--all",
        "--",
    ];
    count_commits(git, repository, arguments.map(str::to_owned).into()).await
}

/// Quanti commit, fino a quello indicato, non si raggiungono né da dove ci si trova né da un riferimento.
pub async fn count_unreachable(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<u64, GitError> {
    let commit = commit.to_string();
    // Un riferimento rotto non impedisce di contare con gli altri.
    let options = ["--count", "--ignore-missing"];
    let others = ["--not", "--exclude=refs/stash", "--all", "--"];
    let arguments = options.into_iter().chain([commit.as_str()]).chain(others);
    count_commits(git, repository, arguments.map(str::to_owned).collect()).await
}

/// Quanti commit del branch corrente, fra quelli che non sono in `since`, si trovano già in un remoto.
pub async fn count_published(
    git: &Git,
    repository: &RepositoryLayout,
    since: &str,
) -> Result<u64, GitError> {
    let count = async |options: &[&str]| {
        let arguments = ["--count", "HEAD", "--not", since];
        let arguments = arguments.iter().chain(options).chain(&["--"]);
        let arguments: Vec<_> = arguments.map(|argument| (*argument).to_owned()).collect();
        count_commits(git, repository, arguments).await
    };
    let (all, mine) = tokio::join!(count(&[]), count(&["--remotes"]));
    Ok(all?.saturating_sub(mine?))
}

async fn count_commits(
    git: &Git,
    repository: &RepositoryLayout,
    arguments: Vec<String>,
) -> Result<u64, GitError> {
    const COMMAND: &str = "rev-list";
    let output = git.reading(repository, COMMAND, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    output
        .trim_end()
        .parse()
        .map_err(|_| GitError::InvalidOutput {
            command: COMMAND,
            reason: format!("unexpected answer {output:?}"),
        })
}

/// Impostazioni di un branch, come il remoto che segue: eliminandolo git le dimentica.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BranchSettings(Vec<(String, String)>);

pub async fn read_branch_settings(
    git: &Git,
    repository: &RepositoryLayout,
    name: &ReferenceName,
) -> Result<BranchSettings, GitError> {
    let arguments = ["--local", "--list", "-z"];
    let output = git
        .reading(repository, "config", arguments)
        .output()
        .await?;
    let section = format!("branch.{name}.");
    let output = String::from_utf8_lossy(&output);
    let settings = output.split_terminator('\0').filter_map(|entry| {
        let (key, value) = entry.split_once('\n')?;
        // Il nome di un branch può contenere punti: dopo il suo c'è solo quello dell'impostazione.
        let setting = key.strip_prefix(&section)?;
        (!setting.contains('.')).then(|| (key.to_owned(), value.to_owned()))
    });
    Ok(BranchSettings(settings.collect()))
}

/// Ricrea un branch eliminato, con le impostazioni che aveva.
pub async fn restore_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
    commit: CommitId,
    settings: &BranchSettings,
) -> Result<(), GitError> {
    create_branch(git, repository, name, commit).await?;
    let BranchSettings(settings) = settings;
    // Uno alla volta: git prenota il file della configurazione.
    for (key, value) in settings {
        let arguments = ["--local", "--add", key, value];
        git.change(repository, "config", arguments).run().await?;
    }
    Ok(())
}
