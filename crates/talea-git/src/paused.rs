//! Operazioni ferme a metà, riconosciute dai file che git lascia fra i suoi dati.

use std::path::Path;
use std::time::SystemTime;

use talea_core::{CommitId, Head, PausedOperation, RepositoryLayout};
use tokio::io::AsyncReadExt;

use crate::arrivals::Arrival;
use crate::error::GitError;
use crate::replay::Pick;
use crate::returning::read_returning;
use crate::runner::Git;
use crate::series::Series;

/// Più di così non serve per capire a che punto si è.
const LONGEST_FILE_BYTES: u64 = 64 * 1024;

pub async fn read_paused(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<PausedOperation>, GitError> {
    let folder = repository.git_dir();
    if let Some(rebase) = read_rebase(git, repository).await? {
        return Ok(Some(rebase));
    }
    if let Some(commit) = read_commit(folder, "MERGE_HEAD").await {
        let message = read(folder, "MERGE_MSG").await;
        let from = message.as_deref().and_then(first_quoted);
        return Ok(Some(PausedOperation::Merge { from, commit }));
    }
    // Un elenco che non si riesce a leggere ferma chi vuole continuare, non chi guarda lo stato.
    let series = Series::read(repository).await.unwrap_or_default();
    let remaining = series.as_ref().map_or(0, Series::remaining);
    let commit = read_special(git, repository, "CHERRY_PICK_HEAD").await?;
    if commit.is_some() {
        return Ok(Some(PausedOperation::CherryPick { commit, remaining }));
    }
    let commit = read_special(git, repository, "REVERT_HEAD").await?;
    if commit.is_some() {
        return Ok(Some(PausedOperation::Revert { commit, remaining }));
    }
    if let Some(series) = series {
        // Può essere concluso il commit in conflitto, e mancare gli altri.
        return Ok(Some(match series.kind() {
            Pick::Copy => PausedOperation::CherryPick { commit, remaining },
            Pick::Opposite => PausedOperation::Revert { commit, remaining },
        }));
    }
    let returning = read_returning(git, repository).await?;
    Ok(returning.map(|known| PausedOperation::WorkReturn { stash: known.stash }))
}

/// Dove si era prima dell'operazione in pausa, se git lo ricorda. `head` è dove ci si trova ora.
pub async fn read_start(
    repository: &RepositoryLayout,
    paused: &PausedOperation,
    head: &Head,
) -> Option<Head> {
    let folder = repository.git_dir();
    match paused {
        // Il branch si sposta solo alla fine.
        PausedOperation::Merge { .. } => Some(head.clone()),
        PausedOperation::Rebase { branch, .. } => {
            let mut start = None;
            for place in ["rebase-merge/orig-head", "rebase-apply/orig-head"] {
                start = start.or(read_commit(folder, place).await);
            }
            let commit = start?;
            Some(match branch.clone() {
                Some(name) => Head::Branch { name, commit },
                None => Head::Detached { commit },
            })
        }
        PausedOperation::CherryPick { .. } | PausedOperation::Revert { .. } => {
            // C'è solo se i commit da applicare erano più di uno.
            let start = read_commit(folder, "sequencer/head").await;
            Some(match (start, head) {
                (Some(commit), Head::Branch { name, .. }) => Head::Branch {
                    name: name.clone(),
                    commit,
                },
                (Some(commit), _) => Head::Detached { commit },
                (None, head) => head.clone(),
            })
        }
        PausedOperation::ApplyPatches { .. } | PausedOperation::WorkReturn { .. } => None,
    }
}

/// Modifiche che git rimetterà nella cartella alla fine di un'operazione, o del prossimo commit. Talea non le
/// usa, ma può averle lasciate il terminale, o chi ha preparato il repository.
pub async fn read_autostashes(git: &Git, repository: &RepositoryLayout) -> Vec<Arrival> {
    const OF_MERGE: &str = "MERGE_AUTOSTASH";
    let folder = repository.git_dir();
    let mut found = Vec::new();
    for place in ["rebase-merge/autostash", "rebase-apply/autostash", OF_MERGE] {
        let is_present = folder.join(place).symlink_metadata().is_ok();
        found.extend(match read_commit(folder, place).await {
            Some(stash) => Some(Arrival::Stash { stash }),
            // Git accetta anche il nome di un riferimento.
            None => is_present.then_some(Arrival::Unknown),
        });
    }
    if is_folder(&repository.common_dir().join("reftable")).await {
        let arguments = ["--verify", "--quiet", OF_MERGE];
        let reading = git.reading(repository, "rev-parse", arguments);
        if reading.output().await.is_ok() {
            found.push(Arrival::Unknown);
        }
    }
    found
}

async fn read_rebase(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<PausedOperation>, GitError> {
    let folder = repository.git_dir();
    let (folder, step, total) = if is_folder(&folder.join("rebase-merge")).await {
        (folder.join("rebase-merge"), "msgnum", "end")
    } else if is_folder(&folder.join("rebase-apply")).await {
        (folder.join("rebase-apply"), "next", "last")
    } else {
        return Ok(None);
    };
    let number = async |name| {
        let text = read(&folder, name).await?;
        text.trim().parse().ok()
    };
    let step = number(step).await.unwrap_or(1);
    let total = number(total).await.unwrap_or(1);
    if read(&folder, "applying").await.is_some() {
        return Ok(Some(PausedOperation::ApplyPatches { step, total }));
    }
    let Some(onto) = read_commit(&folder, "onto").await else {
        return Ok(None);
    };
    let branch = read(&folder, "head-name").await.unwrap_or_default();
    // Rifacendo un'unione git può scrivere solo che cosa sta unendo.
    let commit = match read_special(git, repository, "REBASE_HEAD").await? {
        Some(commit) => Some(commit),
        None => read_commit(repository.git_dir(), "MERGE_HEAD").await,
    };
    Ok(Some(PausedOperation::Rebase {
        branch: branch
            .trim_end()
            .strip_prefix("refs/heads/")
            .map(str::to_owned),
        onto,
        commit,
        step,
        total,
    }))
}

/// Nome con cui git ricorda il risultato dell'ultima unione di due versioni.
const LAST_MERGED: &str = "AUTO_MERGE";

/// Cartella con il risultato dell'ultima unione di due versioni, segni di conflitto compresi. Git la ricorda finché
/// l'operazione è in corso, che sia un'unione, un rebase o la copia di un commit.
pub async fn read_last_merged(git: &Git, repository: &RepositoryLayout) -> Option<String> {
    // Non è un commit, ma si scrive allo stesso modo.
    let tree = read_special(git, repository, LAST_MERGED).await;
    tree.ok().flatten().map(|tree| tree.to_string())
}

/// Ciò che git ricorda del risultato di un'operazione in pausa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastMerged {
    /// Cartella con i file come li ha lasciati.
    Known(String),
    /// Nulla: applicava una patch, o usava una strategia che non lo dice.
    Unknown,
    /// Il risultato di qualcos'altro, o non si può escludere. Di solito l'utente ha ripreso uno stash dal terminale, e
    /// lì dentro ci sono anche le sue modifiche.
    Doubtful,
}

impl LastMerged {
    pub async fn read(git: &Git, repository: &RepositoryLayout, paused: &PausedOperation) -> Self {
        let Some(tree) = read_last_merged(git, repository).await else {
            return Self::Unknown;
        };
        // Che si è fermato git lo scrive subito dopo. Se non lo ha scritto non stava applicando nulla, come fra un
        // commit e l'altro di un rebase.
        let announced = match paused {
            PausedOperation::Merge { .. } => "MERGE_HEAD",
            PausedOperation::Rebase { .. } => "REBASE_HEAD",
            PausedOperation::CherryPick { .. } => "CHERRY_PICK_HEAD",
            PausedOperation::Revert { .. } => "REVERT_HEAD",
            PausedOperation::ApplyPatches { .. } | PausedOperation::WorkReturn { .. } => {
                return Self::Unknown;
            }
        };
        let folder = repository.git_dir();
        if folder.join("rebase-apply").exists() {
            // Con `rebase.backend=apply` git lo scrive prima di unire, e dalle date non si capisce nulla.
            return Self::Unknown;
        }
        // Con il formato `reftable` non sono file, e non lo si può sapere.
        let times = written(&folder.join(LAST_MERGED)).zip(written(&folder.join(announced)));
        let is_own = times.is_some_and(|(merged, announced)| {
            let stashes = stashes_changed(repository);
            merged <= announced && stashes.is_none_or(|changed| changed < merged)
        });
        if is_own {
            Self::Known(tree)
        } else {
            Self::Doubtful
        }
    }
}

fn written(file: &Path) -> Option<SystemTime> {
    file.metadata().and_then(|found| found.modified()).ok()
}

/// L'ultima volta che è cambiato l'elenco degli stash. `git stash pop` lo cambia appena ha rimesso le modifiche, e
/// succede anche mentre un hook lavora: cioè prima che git scriva di essersi fermato.
fn stashes_changed(repository: &RepositoryLayout) -> Option<SystemTime> {
    let list = repository.common_dir().join("logs/refs/stash");
    // Tolto l'ultimo, il file non c'è più.
    written(&list).or_else(|| written(list.parent()?))
}

/// Commit indicato da un riferimento speciale. Di solito è un file; con il formato `reftable` lo sa
/// solo git, e per non chiederglielo a ogni lettura si guarda prima se c'è qualcosa in corso.
async fn read_special(
    git: &Git,
    repository: &RepositoryLayout,
    name: &str,
) -> Result<Option<CommitId>, GitError> {
    let folder = repository.git_dir();
    if let Some(commit) = read_commit(folder, name).await {
        return Ok(Some(commit));
    }
    let is_table = is_folder(&repository.common_dir().join("reftable")).await;
    if !is_table || read(folder, "MERGE_MSG").await.is_none() {
        return Ok(None);
    }
    let arguments = ["--verify", "--quiet", name];
    match git
        .reading(repository, "rev-parse", arguments)
        .output()
        .await
    {
        Ok(output) => Ok(CommitId::parse(String::from_utf8_lossy(&output).trim_end())),
        // Con `--quiet` è la risposta prevista quando non esiste.
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => Ok(None),
        Err(error) => Err(error),
    }
}

async fn read_commit(folder: &Path, name: &str) -> Option<CommitId> {
    // Un merge di più branch insieme ne scrive uno per riga.
    let text = read(folder, name).await?;
    CommitId::parse(text.lines().next()?.trim())
}

/// Contenuto di un file fra i dati di git, se esiste.
pub async fn read(folder: &Path, name: &str) -> Option<String> {
    let file = tokio::fs::File::open(folder.join(name)).await.ok()?;
    let mut content = Vec::new();
    let mut limited = file.take(LONGEST_FILE_BYTES);
    limited.read_to_end(&mut content).await.ok()?;
    Some(String::from_utf8_lossy(&content).into_owned())
}

async fn is_folder(path: &Path) -> bool {
    let kind = tokio::fs::metadata(path).await;
    kind.is_ok_and(|kind| kind.is_dir())
}

/// `Merge branch 'topic' into main` diventa `topic`.
fn first_quoted(message: &str) -> Option<String> {
    let (_, rest) = message.lines().next()?.split_once('\'')?;
    let (name, _) = rest.split_once('\'')?;
    (!name.is_empty()).then(|| name.to_owned())
}
