//! Appunto fra i dati di git: Talea sta togliendo i file di un'operazione in pausa.
//!
//! Se si chiude proprio lì, per git l'operazione è ancora in corso e i suoi conflitti sembrano risolti. Concludendola,
//! il commit direbbe che l'altro branch è già dentro, e il suo lavoro non arriverebbe più. Dallo stage non si capisce:
//! può esserci qualcosa che ci ha messo l'utente.

use std::io::Write;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use talea_core::{PausedOperation, RepositoryLayout};
use tempfile::NamedTempFile;

use crate::error::GitError;

const NAME: &str = "talea-abandoning";

/// Da chiamare prima di toccare qualcosa.
pub fn begin_abandoning(
    repository: &RepositoryLayout,
    paused: &PausedOperation,
) -> Result<(), GitError> {
    let Some(description) = describe(repository, paused) else {
        return Ok(());
    };
    #[cfg(feature = "faults")]
    crate::faults::before_writing().map_err(|error| GitError::file(&place(repository), error))?;
    let written = NamedTempFile::new_in(repository.git_dir()).and_then(|mut file| {
        file.write_all(description.as_bytes())?;
        file.persist(place(repository))?;
        Ok(())
    });
    written.map_err(|error| GitError::file(&place(repository), error))
}

/// Vero se ciò che portava è già stato tolto, almeno in parte.
pub fn is_half_abandoned(repository: &RepositoryLayout, paused: &PausedOperation) -> bool {
    let known = std::fs::read_to_string(place(repository));
    known.is_ok_and(|known| Some(known) == describe(repository, paused))
}

/// Da chiamare se non è più in pausa, o se i suoi file sono di nuovo al loro posto.
pub fn end_abandoning(repository: &RepositoryLayout) {
    if let Err(error) = crate::work_file::remove(&place(repository)) {
        tracing::warn!(%error, "the note about an abandoned operation was not removed");
    }
}

fn place(repository: &RepositoryLayout) -> PathBuf {
    repository.git_dir().join(NAME)
}

/// Il file con cui git ricorda l'operazione, e quando lo ha scritto: se poi se ne comincia una uguale è un altro. Per
/// un rebase è quello in cui segna dove si è fermato, che riscrive ogni volta.
fn describe(repository: &RepositoryLayout, paused: &PausedOperation) -> Option<String> {
    let name = match paused {
        PausedOperation::Merge { .. } => "MERGE_HEAD",
        PausedOperation::CherryPick { .. } => "CHERRY_PICK_HEAD",
        PausedOperation::Revert { .. } => "REVERT_HEAD",
        PausedOperation::Rebase {
            commit: Some(_), ..
        } => "rebase-merge/stopped-sha",
        PausedOperation::Rebase { commit: None, .. }
        | PausedOperation::ApplyPatches { .. }
        | PausedOperation::WorkReturn { .. } => return None,
    };
    let file = repository.git_dir().join(name);
    let content = std::fs::read_to_string(&file).ok()?;
    let written = file.metadata().and_then(|found| found.modified()).ok()?;
    let written = written.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    Some(format!("{name} {written} {}", content.trim_end()))
}
