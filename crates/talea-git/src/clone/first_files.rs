//! L'inizio del lavoro in un repository appena scaricato: il branch per primo, i file per ultimi.
//!
//! Se poi non si riesce a scriverli tutti il resto è già a posto, e quelli che mancano si riconoscono.

use talea_core::{
    AnyBranch, ChosenFiles, FirstFiles, Head, ReferenceName, RepositoryLayout, RepositoryPath,
};

use super::RemoteHead;
use crate::branches::create_branch;
use crate::clearing::write_missing;
use crate::error::GitError;
use crate::filters::read_filtered;
use crate::known_commits::read_absent;
use crate::named_references::NamedReference;
use crate::remotes::follow_branch;
use crate::runner::{Answer, ChangingGit, Git, Network, Reach};
use crate::switching::{point_head, reset_branch};
use crate::text::without_terminal_codes;

/// Fa cominciare il lavoro dallo stesso punto del remoto. Niente se non c'è ancora nulla da cui cominciare.
pub async fn start_from(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &ReferenceName,
    head: &RemoteHead,
) -> Result<Option<Head>, GitError> {
    let head = match head {
        RemoteHead::Branch {
            name,
            commit: there,
        } => {
            let followed = AnyBranch::Remote {
                remote: remote.clone(),
                name: name.clone(),
            };
            let reading = NamedReference::read(git.reader(), repository, followed.full_name());
            let Some(commit) = reading.await?.commit() else {
                let absent = read_absent(git.reader(), repository, &[*there]).await?;
                if absent.is_empty() {
                    // È arrivato, ma qui il suo nome non si può scrivere.
                    let name = name.to_string();
                    return Err(GitError::BranchNotWritten { name });
                }
                // Eliminato proprio adesso.
                return Ok(None);
            };
            create_branch(git, repository, name, commit).await?;
            follow_branch(git, repository, name, Some(&followed)).await?;
            if let Err(error) = remember_main_branch(git, repository, remote, name).await {
                // Serve solo a chi scrive `origin` nel terminale.
                tracing::warn!(%error, "the main branch of the remote is not remembered");
            }
            let name = name.to_string();
            Head::Branch { name, commit }
        }
        RemoteHead::Commit(commit) => Head::Detached { commit: *commit },
        RemoteHead::Nowhere => return Ok(None),
    };
    point_head(git, repository, &head).await?;
    Ok(Some(head))
}

/// Ricorda qual è il branch principale di un remoto, come fa `git clone`.
async fn remember_main_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &ReferenceName,
    name: &ReferenceName,
) -> Result<(), GitError> {
    let arguments = ["set-head", remote.as_str(), name.as_str()];
    let change = git.change(repository, "remote", arguments);
    change.without_stage().run().await.map(drop)
}

/// Aspetta il primo commit su un branch, che seguirà quello con lo stesso nome nel remoto: il primo invio lo creerà.
pub async fn wait_for_first_commit(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &ReferenceName,
    branch: &ReferenceName,
) -> Result<(), GitError> {
    let waiting = Head::Unborn {
        name: branch.to_string(),
    };
    point_head(git, repository, &waiting).await?;
    let merge = format!("refs/heads/{branch}");
    // Uno alla volta: git prenota il file della configurazione.
    for (name, value) in [("remote", remote.as_str()), ("merge", &merge)] {
        let key = format!("branch.{branch}.{name}");
        let change = git.change(repository, "config", ["--local", &key, value]);
        change.without_stage().run().await?;
    }
    Ok(())
}

/// Scrive i file del commit in cui ci si trova. I filtri possono scaricarne altri, come fa Git LFS: può volerci molto,
/// un server può chiedere chi si è, e ci si può fermare.
pub async fn write_first_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    head: &Head,
    network: &Network,
) -> Result<FirstFiles, GitError> {
    let (place, commit) = match head {
        Head::Branch { name, commit } => (["--no-guess".to_owned(), name.clone()], *commit),
        Head::Detached { commit } => (["--detach".to_owned(), commit.to_string()], *commit),
        Head::Unborn { .. } => return Ok(FirstFiles::Written),
    };
    if let Some(sources) = git.sources() {
        // Fra i file possono esserci degli hook, se l'utente li tiene in una cartella con quel nome. Non li ha ancora
        // visti.
        git.beware_of_changes(sources.affected_by_anything(), Reach::OneCommand)?;
    }
    // Senza `--no-overwrite-ignore` sostituirebbe dei file messi lì proprio adesso.
    let options = ["--progress", "--quiet", "--no-overwrite-ignore"];
    let arguments = options.map(str::to_owned).into_iter().chain(place);
    let change = git.change(repository, "switch", arguments);
    let outcome = change.over(network).writing_files().answer().await;
    if outcome.as_ref().is_ok_and(is_complete) {
        return Ok(FirstFiles::Written);
    }
    // Finché lo stage è vuoto sembrano eliminati anche i file che ci sono.
    let settled = reset_branch(git, repository, commit).await;
    let missing = match settled {
        Ok(()) => read_missing(git.reader(), repository).await,
        Err(error) => Err(error),
    };
    let is_interrupted = matches!(outcome, Err(GitError::Interrupted { .. }));
    match &missing {
        // Non è riuscito solo un hook, che parte quando i file ci sono già tutti.
        Ok(missing) if missing.is_empty() => return Ok(FirstFiles::Written),
        Ok(missing) if !is_interrupted => {
            if let Err(error) = write_unfiltered(git, repository, missing).await {
                tracing::warn!(%error, "not even the ordinary files could be written");
            }
        }
        Ok(_) => {}
        Err(error) => tracing::warn!(%error, "the missing files are unknown"),
    }
    if is_interrupted {
        return Ok(FirstFiles::Interrupted);
    }
    let reason = match outcome {
        Ok(answer) => without_terminal_codes(&answer.everything_said()),
        Err(error) => error.to_string(),
    };
    Ok(FirstFiles::Missing { reason })
}

fn is_complete(answer: &Answer) -> bool {
    answer.exit_code == Some(0) && !answer.has_failed_on_a_file()
}

async fn read_missing(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<RepositoryPath>, GitError> {
    let reading = git.reading(repository, "ls-files", ["--deleted", "-z"]);
    let output = reading.output().await?;
    let output = String::from_utf8_lossy(&output);
    let names = output.split_terminator('\0');
    Ok(names.filter_map(RepositoryPath::parse).collect())
}

/// Git si ferma al primo file che un filtro non riesce a convertire, e lascia indietro anche tutti gli altri. Se il
/// server dei file grandi non risponde, il resto del progetto può esserci comunque.
async fn write_unfiltered(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    missing: &[RepositoryPath],
) -> Result<(), GitError> {
    let filtered = read_filtered(git.reader(), repository, missing).await?;
    let ordinary = missing.iter();
    let ordinary = ordinary.filter(|path| !filtered.contains(path.as_str()));
    let ordinary: Vec<_> = ordinary.cloned().collect();
    match ChosenFiles::try_from(ordinary) {
        Ok(files) if !filtered.is_empty() => write_missing(git, repository, &files).await,
        _ => Ok(()),
    }
}
