//! La storia dei posti in cui si è trovato un riferimento, come la tiene git (`git reflog`). Da lì si capisce se un
//! branch di un remoto è stato riscritto. Git la elimina insieme al nome: chi lo toglie solo per riscriverlo la
//! rimette.

use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;

use talea_core::RepositoryLayout;

use crate::known_references::REMOTES;

/// `name` è completo. Niente se non ne ha una.
pub(crate) fn read_log(repository: &RepositoryLayout, name: &str) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(place_of(repository, name)) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

/// Vero se dove si trova adesso questo branch di un remoto ce lo ha portato chi scarica tutto senza badare ai nomi,
/// come un editor. Falso se lo ha inviato l'utente, se dal terminale ha chiesto proprio quello, o se fra i branch del
/// remoto tiene i suoi un altro programma, come `git svn`. Senza una storia non si sa.
pub(crate) fn is_from_a_download(repository: &RepositoryLayout, remote: &str, name: &str) -> bool {
    let full = format!("{REMOTES}{remote}/{name}");
    let log = read_log(repository, &full).ok().flatten();
    let log = String::from_utf8_lossy(log.as_deref().unwrap_or_default()).into_owned();
    let Some(last) = log.lines().next_back() else {
        return true;
    };
    let why = last.split_once('\t').map_or("", |(_, why)| why);
    let is_download = ["fetch", "pull", "clone"]
        .iter()
        .any(|it| why.starts_with(it));
    is_download && !is_asked(why, remote, name)
}

/// `why` è il comando che lo ha scritto, come `fetch origin topic: storing head`. In ogni lingua è in inglese.
fn is_asked(why: &str, remote: &str, name: &str) -> bool {
    let there = format!("refs/heads/{name}");
    let here = format!("{REMOTES}{remote}/{name}");
    let words = why.split([' ', ':']).filter(|word| *word != remote);
    let mut words = words.map(|word| word.trim_start_matches('+'));
    words.any(|word| [name, &there, &here].contains(&word))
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
    use super::is_asked;

    #[test]
    fn a_branch_that_the_user_asked_for_is_recognised() {
        let request = "fetch origin refs/pull/12/head:refs/remotes/origin/pr/12: storing head";
        for (why, name) in [
            (request, "pr/12"),
            ("fetch origin team/topic: fast-forward", "team/topic"),
            ("pull origin team/topic: storing head", "team/topic"),
            (
                "fetch origin +refs/heads/a/b:refs/remotes/origin/a/b: forced-update",
                "a/b",
            ),
        ] {
            assert!(is_asked(why, "origin", name), "{why}");
        }
        for why in [
            "fetch origin: storing head",
            "fetch --all: storing head",
            "fetch origin Team/topic: storing head",
            "fetch origin team/topics: storing head",
            request,
        ] {
            assert!(!is_asked(why, "origin", "team/topic"), "{why}");
        }
        // Un remoto può chiamarsi come un branch.
        assert!(!is_asked("fetch a/b: storing head", "a/b", "a/b"));
    }
}
