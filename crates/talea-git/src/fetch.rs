//! Scaricare ciò che c'è di nuovo in un remoto.

mod download;
mod followed;
mod namesakes;

use talea_core::{CommitId, ReferenceName, RepositoryLayout};

use self::download::{Download, Wanted};
pub use self::followed::{Arrived, fetch_followed};
pub use self::namesakes::Namesakes;
use crate::error::GitError;
use crate::named_references::NamedReference;
use crate::network_failure::network_failure;
use crate::runner::{ChangingGit, Network};

const COMMAND: &str = "fetch";

/// Scarica i commit nuovi di un remoto e aggiorna ciò che si sa dei suoi branch. I branch dell'utente e i suoi file
/// non cambiano. `remote` è fra quelli di [`crate::read_remotes`].
pub async fn fetch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    network: &Network,
) -> Result<(), GitError> {
    let download = Download {
        git,
        repository,
        remote,
        network,
    };
    fetch_with(&download, Wanted::default()).await
}

/// Come [`fetch`], la prima volta: anche i tag che non portano a nessun branch. `main` è il branch principale del
/// remoto, se si sa.
pub async fn fetch_everything(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    main: Option<&ReferenceName>,
    network: &Network,
) -> Result<(), GitError> {
    let download = Download {
        git,
        repository,
        remote,
        network,
    };
    let wanted = Wanted {
        all_tags: true,
        main,
        also: None,
    };
    fetch_with(&download, wanted).await
}

async fn fetch_with(download: &Download<'_>, wanted: Wanted<'_>) -> Result<(), GitError> {
    download.look_first(wanted.main).await?;
    let answer = download.run(wanted).await?;
    if answer.exit_code == Some(0) {
        Ok(())
    } else {
        Err(network_failure(answer, COMMAND))
    }
}

/// Scarica un solo branch, e dice a che commit si trova adesso. Niente se nel remoto non c'è più.
pub async fn fetch_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    name: &ReferenceName,
    network: &Network,
) -> Result<Option<CommitId>, GitError> {
    let known = format!("refs/remotes/{remote}/{name}");
    let names = format!("+refs/heads/{name}:{known}");
    let arguments = [
        "--progress",
        "--no-write-fetch-head",
        "--end-of-options",
        remote,
        &names,
    ];
    let change = git.change(repository, COMMAND, arguments);
    let answer = change.over(network).answer().await?;
    if answer.git_says("couldn't find remote ref") {
        return Ok(None);
    }
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    let known = NamedReference::read_listed(git.reader(), repository, known).await?;
    Ok(known.commit())
}

/// Scarica dei commit precisi, con tutto ciò che serve a leggerli. Nessun branch ci porta: dopo qualche settimana, se
/// nessuno li ha voluti, git li elimina. `place` è un remoto o un indirizzo.
pub async fn fetch_commits(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    place: &str,
    commits: &[CommitId],
    network: &Network,
) -> Result<(), GitError> {
    let fixed = [
        "--progress",
        "--no-write-fetch-head",
        "--no-tags",
        "--end-of-options",
        place,
    ];
    let commits = commits.iter().map(ToString::to_string);
    let arguments = fixed.map(str::to_owned).into_iter().chain(commits);
    let change = git.change(repository, COMMAND, arguments);
    let answer = change.over(network).answer().await?;
    if answer.exit_code == Some(0) {
        Ok(())
    } else {
        Err(network_failure(answer, COMMAND))
    }
}

/// Vero se nel remoto c'è un branch, o un tag, con quel nome completo.
pub async fn is_in_remote(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    name: &str,
    network: &Network,
) -> Result<bool, GitError> {
    const COMMAND: &str = "ls-remote";
    let change = git.change(repository, COMMAND, ["--end-of-options", remote, name]);
    let answer = change.over(network).answer().await?;
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    // Cerca anche i nomi che finiscono così.
    let output = String::from_utf8_lossy(&answer.stdout);
    let mut names = output.lines().filter_map(|line| line.split_once('\t'));
    Ok(names.any(|(_, found)| found == name))
}
