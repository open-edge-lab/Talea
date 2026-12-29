//! Scaricare ciò che c'è di nuovo in un remoto.

mod followed;

use std::collections::BTreeSet;

use talea_core::{AnyBranch, CommitId, ReferenceName, RemoteBranch, RepositoryLayout};

pub use self::followed::{Arrived, fetch_followed};

use crate::error::GitError;
use crate::named_references::NamedReference;
use crate::network_failure::network_failure;
use crate::push::forget_remote_branch;
use crate::references::read_references;
use crate::runner::{Answer, ChangingGit, Network};

const COMMAND: &str = "fetch";

/// Scarica i commit nuovi di un remoto e aggiorna ciò che si sa dei suoi branch. I branch dell'utente e i suoi file
/// non cambiano. `remote` è fra quelli di [`crate::read_remotes`].
pub async fn fetch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    network: &Network,
) -> Result<(), GitError> {
    fetch_with(git, repository, remote, None, network).await
}

/// Come [`fetch`], la prima volta: anche i tag che non portano a nessun branch.
pub async fn fetch_everything(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    network: &Network,
) -> Result<(), GitError> {
    fetch_with(git, repository, remote, Some("--tags"), network).await
}

async fn fetch_with(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    tags: Option<&str>,
    network: &Network,
) -> Result<(), GitError> {
    let answer = fetch_also(git, repository, remote, tags, None, network).await?;
    if answer.exit_code == Some(0) {
        Ok(())
    } else {
        Err(network_failure(answer, COMMAND))
    }
}

/// `also` è un'impostazione che vale solo per questa volta.
async fn fetch_also(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    tags: Option<&str>,
    also: Option<&(String, String)>,
    network: &Network,
) -> Result<Answer, GitError> {
    let run = async || {
        let fixed = [
            "--progress",
            // Chi lavora anche dal terminale può averci lasciato qualcosa da unire.
            "--no-write-fetch-head",
        ];
        let named = ["--end-of-options", remote];
        let arguments = fixed.into_iter().chain(tags).chain(named);
        let mut change = git.change(repository, COMMAND, arguments);
        if let Some((key, value)) = also {
            change = change.with_setting(key, value.clone());
        }
        change.over(network).answer().await
    };
    let mut answer = run().await?;
    // Così finisce se ha ricevuto i commit ma non ha potuto aggiornare tutti i branch. Il perché non sempre lo scrive.
    if answer.exit_code == Some(1) && forget_replaced(git, repository, remote, network).await? {
        answer = run().await?;
    }
    Ok(answer)
}

/// Dimentica i branch di un remoto al cui posto ce n'è un altro: se `a` non c'è più ed è nato `a/b`, finché si ricorda
/// il primo non c'è posto per il secondo. Gli altri restano, anche se nel remoto non ci sono più: possono essere
/// l'ultima traccia di qualche commit. Vero se ce n'erano.
async fn forget_replaced(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    network: &Network,
) -> Result<bool, GitError> {
    const COMMAND: &str = "ls-remote";
    let Some(remote) = ReferenceName::parse(remote) else {
        return Ok(false);
    };
    let arguments = ["--heads", "--end-of-options", remote.as_str()];
    let listing = git.change(repository, COMMAND, arguments);
    let answer = listing.over(network).keeping_output().answer().await?;
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    let output = String::from_utf8_lossy(&answer.stdout);
    let names = output.lines().filter_map(|line| line.split_once('\t'));
    // I nomi li sceglie il server, e possono essere tantissimi: si cercano, senza confrontarli tutti.
    let names: BTreeSet<_> = names
        .filter_map(|(_, name)| name.strip_prefix("refs/heads/"))
        .collect();
    let is_replaced = |name: &str| {
        let folder = format!("{name}/");
        let mut inside = names.range(folder.as_str()..);
        let mut above = name.match_indices('/').map(|(end, _)| &name[..end]);
        !names.contains(name)
            && (inside.next().is_some_and(|it| it.starts_with(&folder))
                || above.any(|folder| names.contains(folder)))
    };
    let known = read_references(git.reader(), repository).await?;
    let known = known.remote_branches.into_iter();
    let known = known.filter(|known| known.remote == remote.as_str() && is_replaced(&known.name));
    let mut has_forgotten = false;
    for RemoteBranch { name, commit, .. } in known {
        let Some(name) = ReferenceName::parse(name) else {
            continue;
        };
        let remote = remote.clone();
        let branch = AnyBranch::Remote { remote, name };
        forget_remote_branch(git, repository, &branch, commit).await?;
        has_forgotten = true;
    }
    Ok(has_forgotten)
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
    let known = NamedReference::read(git.reader(), repository, known).await?;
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
