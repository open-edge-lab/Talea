//! File con cui git si prenota una modifica: finché esistono, nessun altro può modificare la stessa cosa.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::error::GitError;

/// Attesa che un altro programma finisca di usare il repository: di solito bastano pochi millisecondi.
const PATIENCE: Duration = Duration::from_secs(3);
const NEXT_LOOK: Duration = Duration::from_millis(50);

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

pub async fn wait_until_free(lock: &Path) -> Result<(), GitError> {
    let give_up = Instant::now() + PATIENCE;
    while lock.symlink_metadata().is_ok() {
        if Instant::now() > give_up {
            let lock = lock.to_owned();
            return Err(GitError::Busy { lock });
        }
        tokio::time::sleep(NEXT_LOOK).await;
    }
    Ok(())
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
