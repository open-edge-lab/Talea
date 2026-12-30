//! Creazione, nome ed eliminazione dei branch.

use talea_core::{CommitId, ReferenceName, RepositoryLayout};

use crate::error::GitError;
use crate::exclusive_commits::{OWN_PLACES, count_commits};
use crate::named_references::NamedReference;
use crate::remote_names::refuse_forbidden;
use crate::runner::{Answer, ChangingGit, Git};

const COMMAND: &str = "branch";

pub async fn create_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
    start: CommitId,
) -> Result<(), GitError> {
    refuse_forbidden(name)?;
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
    refuse_forbidden(new_name)?;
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
    let series = [
        branch.as_str(),
        "--not",
        &format!("--exclude={branch}"),
        // Uno stash non è un posto in cui cercare dei commit.
        "--exclude=refs/stash",
        OWN_PLACES,
        "--all",
    ];
    count_commits(git, repository, &series).await
}

/// Quanti commit ha un branch locale in più rispetto a uno. Nessuno se il branch non c'è.
pub async fn count_added_since(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    name: &ReferenceName,
) -> Result<u64, GitError> {
    let branch = NamedReference::branch(name);
    let known = NamedReference::read(git, repository, branch).await?;
    let Some(tip) = known.commit().filter(|tip| *tip != commit) else {
        return Ok(0);
    };
    count_commits(git, repository, &[&format!("{commit}..{tip}")]).await
}

/// Quanti commit, fino a quello indicato, non si raggiungono né da dove ci si trova né da un riferimento.
pub async fn count_unreachable(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<u64, GitError> {
    let series = [
        // Un riferimento rotto non impedisce di contare con gli altri.
        "--ignore-missing",
        &commit.to_string(),
        "--not",
        "--exclude=refs/stash",
        OWN_PLACES,
        "--all",
    ];
    count_commits(git, repository, &series).await
}

/// Quanti commit del branch corrente, fra quelli che non sono in `since`, si trovano già in un remoto.
pub async fn count_published(
    git: &Git,
    repository: &RepositoryLayout,
    since: &str,
) -> Result<u64, GitError> {
    let after = ["HEAD", "--not", since];
    let not_sent = ["HEAD", "--not", since, "--remotes"];
    let (all, mine) = tokio::join!(
        count_commits(git, repository, &after),
        count_commits(git, repository, &not_sent),
    );
    Ok(all?.saturating_sub(mine?))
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
