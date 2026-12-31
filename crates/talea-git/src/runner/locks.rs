//! File con cui git si prenota una modifica: finché esistono, nessun altro può modificare la stessa cosa.

use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::error::GitError;

/// Attesa che un altro programma finisca di usare il repository: di solito bastano pochi millisecondi.
pub const PATIENCE: Duration = Duration::from_secs(3);
const NEXT_LOOK: Duration = Duration::from_millis(50);

/// Ciò che scrive nella prenotazione dello stage chi rinuncia a un'unione: da lì in poi non serve a nessuno.
pub const GIVEN_UP: &str = "talea: the merge was given up";

/// Quanto può metterci git ad accorgersene, dopo averla trovata. Togliendola prima tornerebbe indietro da solo.
const TIME_TO_NOTICE: Duration = Duration::from_secs(10);

/// File con cui git prenota una modifica allo stage.
pub fn index_lock(repository: &RepositoryLayout) -> PathBuf {
    repository.git_dir().join("index.lock")
}

/// File con cui git prenota ciò che un commit cambia: stage, testa e branch corrente.
pub fn possible_locks(repository: &RepositoryLayout) -> Vec<PathBuf> {
    let head = repository.git_dir().join("HEAD");
    let branch = std::fs::read_to_string(&head).ok().and_then(|head| {
        let branch = head.strip_prefix("ref: ")?.trim_end();
        // Il contenuto del file lo può aver scritto chiunque.
        RepositoryPath::parse(branch)
    });
    let branch = branch.map(|branch| repository.common_dir().join(format!("{branch}.lock")));
    let known = [index_lock(repository), head.with_extension("lock")];
    known.into_iter().chain(branch).collect()
}

/// File con cui git prenota ciò che cambia un comando in rete: branch remoti, tag e impostazioni.
pub fn network_locks(repository: &RepositoryLayout) -> Vec<PathBuf> {
    let common = repository.common_dir();
    let known = [
        "config.lock",
        "packed-refs.lock",
        "reftable/tables.list.lock",
        "shallow.lock",
    ];
    let mut locks: Vec<_> = known.iter().map(|name| common.join(name)).collect();
    let mut folders = vec![common.join("refs/remotes"), common.join("refs/tags")];
    while let Some(folder) = folders.pop() {
        for entry in folder.read_dir().into_iter().flatten().flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push(entry.path()),
                Ok(_) if entry.path().extension().is_some_and(|end| end == "lock") => {
                    locks.push(entry.path());
                }
                _ => {}
            }
        }
    }
    locks
}

/// Come [`wait_for_stage`], per il tempo che un comando concede agli altri. Va fatto prima di togliere dei file dalla
/// cartella: se no resterebbero via per tutta l'attesa.
pub async fn wait_until_stage_is_free(repository: &RepositoryLayout) -> Result<(), GitError> {
    wait_for_stage(repository, PATIENCE).await
}

/// Aspetta che nessun altro programma stia usando lo stage.
pub async fn wait_for_stage(
    repository: &RepositoryLayout,
    patience: Duration,
) -> Result<(), GitError> {
    wait_until_free(&index_lock(repository), patience).await
}

pub async fn wait_until_free(lock: &Path, patience: Duration) -> Result<(), GitError> {
    let give_up = Instant::now() + patience;
    while let Ok(found) = lock.symlink_metadata() {
        if is_given_up(lock, &found) && std::fs::remove_file(lock).is_ok() {
            tracing::warn!("the lock of a merge that was given up had been left behind");
            continue;
        }
        if Instant::now() > give_up {
            let lock = lock.to_owned();
            return Err(GitError::Busy { lock });
        }
        tokio::time::sleep(NEXT_LOOK).await;
    }
    Ok(())
}

/// Aspetta che un comando appena partito si prenoti una modifica. Di solito bastano pochi millesimi, ma il PC può
/// essere occupato.
pub async fn wait_until_taken(lock: &Path) -> Result<(), GitError> {
    const LONGEST: Duration = Duration::from_secs(30);
    const NEXT_LOOK: Duration = Duration::from_millis(3);
    let give_up = Instant::now() + LONGEST;
    while lock.symlink_metadata().is_err() {
        if Instant::now() > give_up {
            let lock = lock.to_owned();
            return Err(GitError::Busy { lock });
        }
        tokio::time::sleep(NEXT_LOOK).await;
    }
    Ok(())
}

/// Vero se l'ha lasciata un'unione che ha rinunciato, e Talea si è chiusa prima di toglierla.
fn is_given_up(lock: &Path, found: &Metadata) -> bool {
    let is_short = found.is_file() && found.len() < 100;
    let age = found.modified().ok().and_then(|at| at.elapsed().ok());
    is_short
        && age.is_some_and(|age| age > TIME_TO_NOTICE)
        && std::fs::read(lock).is_ok_and(|content| content.trim_ascii() == GIVEN_UP.as_bytes())
}

/// Un git chiuso di forza non riesce a togliere la propria prenotazione, e il repository resterebbe
/// bloccato. Quella di un altro programma, più vecchia, non si tocca.
pub fn remove_lock_left_behind(lock: &Path, started_at: SystemTime) {
    let created = lock.symlink_metadata().and_then(|lock| lock.modified());
    if created.is_ok_and(|created| created >= started_at)
        && let Err(error) = std::fs::remove_file(lock)
    {
        tracing::warn!(%error, "the lock of an interrupted change was not removed");
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::{Duration, SystemTime};

    use super::{GIVEN_UP, wait_until_free};

    #[tokio::test]
    async fn only_a_lock_nobody_needs_is_removed() {
        let folder = tempfile::tempdir().unwrap();
        let lock = folder.path().join("index.lock");
        let given_up = format!("{GIVEN_UP}\n");
        for (content, age, is_free) in [
            (given_up.as_str(), 60, true),
            (given_up.as_str(), 1, false),
            ("", 60, false),
            ("DIRC", 60, false),
        ] {
            std::fs::write(&lock, content).unwrap();
            let file = File::options().write(true).open(&lock).unwrap();
            let at = SystemTime::now() - Duration::from_secs(age);
            file.set_modified(at).unwrap();
            drop(file);
            let waited = wait_until_free(&lock, Duration::from_millis(1)).await;
            assert_eq!(waited.is_ok(), is_free, "{content:?} {age}");
            assert_eq!(lock.exists(), !is_free, "{content:?} {age}");
        }
    }
}
