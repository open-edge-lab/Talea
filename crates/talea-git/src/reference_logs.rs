//! La storia dei posti in cui si è trovato un riferimento, come la tiene git (`git reflog`). Da lì si capisce se un
//! branch di un remoto è stato riscritto. Git la elimina insieme al nome: chi lo toglie solo per riscriverlo la
//! rimette.

use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;

use talea_core::RepositoryLayout;

/// `name` è completo. Niente se non ne ha una.
pub(crate) fn read_log(repository: &RepositoryLayout, name: &str) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(place_of(repository, name)) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

/// Vero se dove si trova adesso ce lo ha portato un invio.
pub(crate) fn is_last_sent(repository: &RepositoryLayout, name: &str) -> bool {
    let log = read_log(repository, name)
        .ok()
        .flatten()
        .unwrap_or_default();
    // Git lo scrive così in ogni lingua.
    log.trim_ascii_end().ends_with(b"\tupdate by push")
}

/// Va fatto prima di riscrivere il nome: poi git ci aggiunge da sé dove si trova adesso. Se intanto qualcuno lo ha già
/// riscritto, resta la sua.
pub(crate) fn put_log_back(
    repository: &RepositoryLayout,
    name: &str,
    log: &[u8],
) -> io::Result<()> {
    let place = place_of(repository, name);
    if let Some(folder) = place.parent() {
        std::fs::create_dir_all(folder)?;
    }
    match OpenOptions::new().write(true).create_new(true).open(place) {
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        created => created?.write_all(log),
    }
}

/// Di un nome che poi non si è potuto riscrivere: un giorno ci può stare una cartella.
pub(crate) fn remove_log(repository: &RepositoryLayout, name: &str) -> io::Result<()> {
    match std::fs::remove_file(place_of(repository, name)) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

fn place_of(repository: &RepositoryLayout, name: &str) -> PathBuf {
    repository.common_dir().join("logs").join(name)
}
