//! La storia dei posti in cui si è trovato un riferimento, come la tiene git (`git reflog`). Da lì si capisce se un
//! branch di un remoto è stato riscritto. Git la elimina insieme al nome: chi lo toglie solo per riscriverlo la
//! rimette.

use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;

use talea_core::RepositoryLayout;

use crate::object_id::ObjectId;

/// `name` è completo. Niente se non ne ha una.
pub(crate) fn read_log(repository: &RepositoryLayout, name: &str) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(place_of(repository, name)) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

/// Uno dei posti in cui si è trovato un nome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    pub to: ObjectId,
    /// Vero se ce lo ha portato un invio dell'utente.
    pub is_sent: bool,
}

/// Dove si è trovato `name`, che è completo, dopo quel commit: dal più vecchio. Niente se la storia non arriva fin lì.
pub(crate) fn read_steps_since(
    repository: &RepositoryLayout,
    name: &str,
    commit: ObjectId,
) -> Vec<Step> {
    let log = read_log(repository, name).ok().flatten();
    let log = String::from_utf8_lossy(log.as_deref().unwrap_or_default()).into_owned();
    steps_since(&log, commit)
}

/// Ogni riga dice da dove, verso dove, chi, quando e perché. In ogni lingua il perché è in inglese.
fn steps_since(log: &str, commit: ObjectId) -> Vec<Step> {
    /// Gli altri li ricorda chi li ha visti.
    const MOST: usize = 100;
    let mut found = Vec::new();
    for line in log.lines().rev().take(MOST) {
        let mut ids = line.splitn(3, ' ');
        let mut next = || ObjectId::parse(ids.next()?);
        let (Some(from), Some(to)) = (next(), next()) else {
            break;
        };
        if to != commit {
            let is_sent = line.ends_with("\tupdate by push");
            found.push(Step { to, is_sent });
        }
        // Dopo un clone la storia comincia quando ci si sposta da lì.
        if to == commit || from == commit {
            found.reverse();
            return found;
        }
    }
    Vec::new()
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

#[cfg(test)]
mod tests {
    use super::{Step, steps_since};
    use crate::object_id::ObjectId;

    #[test]
    fn the_steps_after_a_commit_are_read() {
        let id = |digit: &str| ObjectId::parse(&digit.repeat(40)).unwrap();
        let line = |from: &str, to: &str, why: &str| {
            let who = "A B <a@b.c> 1700000000 +0100";
            format!("{} {} {who}\t{why}\n", id(from), id(to))
        };
        let log = [
            line("0", "1", "fetch origin: storing head"),
            line("1", "2", "update by push"),
            line("2", "3", "fetch: fast-forward"),
        ]
        .concat();
        let step = |to, is_sent| Step {
            to: id(to),
            is_sent,
        };
        let both = [step("2", true), step("3", false)];
        assert_eq!(steps_since(&log, id("1")), both);
        let (_, later) = log.split_once('\n').unwrap();
        assert_eq!(steps_since(later, id("1")), both);
        assert_eq!(steps_since(&log, id("3")), []);
        assert_eq!(steps_since(&log, id("9")), []);
        assert_eq!(steps_since("", id("1")), []);
    }
}
