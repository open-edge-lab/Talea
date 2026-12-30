//! Nomi che qui non si possono dare a un file.
//!
//! Un branch come `aux` su Windows non si può ricordare, e nemmeno uno con un nome lunghissimo. Le versioni recenti di
//! git, invece di lasciarli stare, non aggiornano nemmeno gli altri.

use std::path::Path;

use talea_core::{ReferenceName, RepositoryLayout, WhyLeftOut};

use crate::error::GitError;
use crate::known_references::{REMOTES, TAGS};
use crate::work_file::{IS_CASE_IGNORED, folded};

/// Nomi che per Windows sono dispositivi, anche seguiti da un punto e da altro.
const DEVICES: [&str; 6] = ["aux", "con", "conin$", "conout$", "nul", "prn"];

/// Seguiti da una cifra.
const PORTS: [&str; 2] = ["com", "lpt"];

/// Per cambiare `main` git prenota il suo file creando `main.lock`.
const LOCK: &str = ".lock";

/// Il posto che c'è qui per i branch di un remoto, o per i tag.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Room {
    /// Quanto è già lungo il percorso della cartella, dove il sistema mette un limite a tutto il percorso.
    used: Option<usize>,
    /// Vero fra i branch, dove `HEAD` ricorda qual è quello principale.
    has_head: bool,
}

impl Room {
    pub fn for_branches(repository: &RepositoryLayout, remote: &str, has_long_paths: bool) -> Self {
        let folder = repository.common_dir().join(format!("{REMOTES}{remote}/"));
        Self {
            used: length_of(&folder, has_long_paths),
            has_head: true,
        }
    }

    pub fn for_tags(repository: &RepositoryLayout, has_long_paths: bool) -> Self {
        Self {
            used: length_of(&repository.common_dir().join(TAGS), has_long_paths),
            has_head: false,
        }
    }

    /// Perché qui non si può ricordare. Che sia un nome ammesso da git lo si è già controllato.
    pub fn refuses(self, name: &str) -> Option<WhyLeftOut> {
        if self.is_forbidden(name) {
            Some(WhyLeftOut::NotAllowed)
        } else {
            (!self.fits(name)).then_some(WhyLeftOut::TooLong)
        }
    }

    /// Vero se non ci può stare, comunque sia lunga la cartella. Uno così può averlo già scritto git dal terminale.
    pub fn is_forbidden(self, name: &str) -> bool {
        let first = name.split('/').next().unwrap_or(name);
        let is_head = IS_CASE_IGNORED && self.has_head && folded(first) == "head";
        is_head || !name.split('/').all(is_allowed)
    }

    fn fits(self, name: &str) -> bool {
        /// Vale per ogni parte di un percorso, su ogni sistema.
        const LONGEST_PART: usize = 255 - LOCK.len();
        /// Oltre, git per Windows si rifiuta: se non glielo si permette con `core.longpaths`.
        const LONGEST_PATH: usize = 259 - LOCK.len();
        /// La storia di ogni nome sta in un'altra cartella, che è un po' più lunga.
        const LONGEST_FOLDER: usize = 247 - "logs/".len();
        let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
        name.split('/').all(|part| size_of(part) <= LONGEST_PART)
            && self.used.is_none_or(|used| {
                used + size_of(name) <= LONGEST_PATH && used + size_of(folder) <= LONGEST_FOLDER
            })
    }
}

/// Vero se qui nessun branch, e nessun tag, può chiamarsi così.
pub fn is_forbidden_here(name: &ReferenceName) -> bool {
    Room::default().is_forbidden(name.as_str())
}

/// Da chiamare prima di scrivere un nome nuovo: con `main.LOCK` git non toccherebbe più `main`.
pub(crate) fn refuse_forbidden(name: &ReferenceName) -> Result<(), GitError> {
    if is_forbidden_here(name) {
        let name = name.to_string();
        return Err(GitError::NameNotAllowed { name });
    }
    Ok(())
}

/// Niente se il sistema non mette un limite a tutto il percorso, o se è così lontano da non contare.
fn length_of(folder: &Path, has_long_paths: bool) -> Option<usize> {
    let folder = folder.to_string_lossy();
    // Non fa parte del percorso: dice solo come leggerlo.
    let folder = folder.strip_prefix(r"\\?\").unwrap_or(&folder);
    (cfg!(windows) && !has_long_paths).then(|| size_of(folder))
}

/// Come la misura il sistema.
fn size_of(text: &str) -> usize {
    if cfg!(windows) {
        text.encode_utf16().count()
    } else {
        text.len()
    }
}

/// Quanti altri nomi, uno dopo l'altro, questo impedisce di cambiare. Git si accorge solo di `.lock`, ma dove il disco
/// non distingue le maiuscole `main.LOCK` è lo stesso file: finché c'è, `main` non si può più toccare. E finché c'è
/// `main.LOCK.LOCK`, nemmeno lui.
pub(crate) fn lock_depth(name: &str) -> usize {
    if !IS_CASE_IGNORED {
        return 0;
    }
    let place = folded(name);
    let ends = place.split('/').map(|part| {
        let mut rest = part;
        std::iter::from_fn(|| {
            rest = rest.strip_suffix(LOCK)?;
            Some(())
        })
        .count()
    });
    ends.sum()
}

fn is_a_lock(part: &str) -> bool {
    folded(part).ends_with(LOCK)
}

fn is_allowed(part: &str) -> bool {
    !(IS_CASE_IGNORED && is_a_lock(part)) && (!cfg!(windows) || is_allowed_by_windows(part))
}

fn is_allowed_by_windows(part: &str) -> bool {
    let start = part.split('.').next().unwrap_or(part).to_lowercase();
    let is_port = PORTS.iter().any(|port| {
        let number = start.strip_prefix(port).map(str::as_bytes);
        matches!(number, Some([b'1'..=b'9']))
    });
    let is_device = is_port || DEVICES.contains(&start.as_str());
    !is_device && !part.ends_with('.') && !part.contains(['<', '>', '"', '|'])
}

#[cfg(test)]
mod tests {
    use talea_core::WhyLeftOut::{NotAllowed, TooLong};

    use super::{LOCK, Room, is_allowed_by_windows, lock_depth};
    use crate::work_file::IS_CASE_IGNORED;

    #[test]
    fn a_device_cannot_be_a_file() {
        let allowed = [
            "main",
            "auxiliary",
            "com",
            "com10",
            "lpt0",
            "x.aux",
            "console",
        ];
        for name in allowed {
            assert!(is_allowed_by_windows(name), "{name}");
        }
        let refused = [
            "aux", "AUX.txt", "Con", "nul", "com1", "LPT9.a", "fix<1>", "a|b", "\"a\"", "a.",
        ];
        for name in refused {
            assert!(!is_allowed_by_windows(name), "{name}");
        }
    }

    #[test]
    fn nobody_takes_the_place_of_a_file_of_git() {
        let branches = Room {
            has_head: true,
            ..Room::default()
        };
        for name in ["main.LOCK", "main.Lock/x", "x/main.lOCK", "head", "Head/x"] {
            let why = branches.refuses(name);
            assert_eq!(why, IS_CASE_IGNORED.then_some(NotAllowed), "{name}");
        }
        assert_eq!(Room::default().refuses("head"), None);
        for name in ["x/head", "headless", "main.locked", "lock"] {
            assert_eq!(branches.refuses(name), None, "{name}");
        }
    }

    #[test]
    fn whoever_blocks_another_goes_first() {
        let expected = [
            ("main", 0),
            ("x/main.LOCK", 1),
            ("main.lock.LOCK", 2),
            ("main.LOCK/x.Lock", 2),
            ("main.locked", 0),
        ];
        for (name, depth) in expected {
            let depth = if IS_CASE_IGNORED { depth } else { 0 };
            assert_eq!(lock_depth(name), depth, "{name}");
        }
    }

    #[test]
    fn a_name_can_be_too_long() {
        let anywhere = Room::default();
        assert_eq!(anywhere.refuses(&"x".repeat(250)), None);
        assert_eq!(anywhere.refuses(&"x".repeat(251)), Some(TooLong));
        assert_eq!(
            anywhere.refuses(&"x/".repeat(500).replace("/x", "/xy")[..999]),
            None
        );
        let here = Room {
            used: Some(60),
            ..Room::default()
        };
        let longest = 259 - 60 - LOCK.len();
        assert_eq!(here.refuses(&"x".repeat(longest)), None);
        assert_eq!(here.refuses(&"x".repeat(longest + 1)), Some(TooLong));
        // Una cartella deve lasciare il posto a un file.
        let folder = "x".repeat(247 - "logs/".len() - 60);
        assert_eq!(here.refuses(&format!("{folder}/y")), None);
        assert_eq!(here.refuses(&format!("{folder}x/y")), Some(TooLong));
    }
}
