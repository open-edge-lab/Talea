//! Posti fra i file di lavoro da cui possono arrivare dei programmi.

use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;

use crate::settings::without_steps_back;
use crate::work_file::is_link;

/// Collegamenti, uno dopo l'altro, oltre i quali si rinuncia: come Linux.
const MOST_LINKS: usize = 40;

/// Caratteri che macOS può ignorare confrontando i nomi, gli stessi di cui tiene conto git.
const IGNORED: &[std::ops::RangeInclusive<char>] = &[
    '\u{200c}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{206a}'..='\u{206f}',
    '\u{feff}'..='\u{feff}',
];

/// Accenti che si uniscono alla lettera che li precede.
const ACCENTS: std::ops::RangeInclusive<char> = '\u{300}'..='\u{36f}';

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourcePlace {
    /// Un file o una cartella, che ogni commit può avere diversi.
    WorkTree(String),
    /// Ci si arriva da un collegamento che può cambiare anche lui, o non si riesce a sapere dove porti.
    Unknown,
}

impl SourcePlace {
    /// Dove si trova davvero `path`, che può non esistere ancora: un altro commit può averlo. Niente se i
    /// file di lavoro non lo riguardano, perché è fra i dati di git o in una cartella dell'utente.
    pub fn of(repository: &RepositoryLayout, path: &Path) -> Option<Self> {
        let mut path = path.to_owned();
        for _ in 0..MOST_LINKS {
            // Dal primo che si incontra: ciò che viene prima è già un percorso vero.
            let links = path.ancestors().filter(|step| is_link(step));
            let Some(link) = links.last() else {
                return match real(&path) {
                    Some(real) => name_in_work_tree(repository, &real).map(Self::WorkTree),
                    None => Some(Self::Unknown),
                };
            };
            let folder = link
                .parent()
                .and_then(|folder| Some((folder, real(folder)?)));
            let (Some((folder, real_folder)), Ok(target)) = (folder, link.read_link()) else {
                return Some(Self::Unknown);
            };
            if name_in_work_tree(repository, &real_folder).is_some() {
                return Some(Self::Unknown);
            }
            // Fuori dai file di lavoro il collegamento resta quello che è.
            let mut followed = without_steps_back(&folder.join(target));
            followed.extend(path.strip_prefix(link).into_iter().flatten());
            path = followed;
        }
        Some(Self::Unknown)
    }

    /// Vero se scrivendo un file con questo nome può cambiare ciò che si trova qui.
    pub fn is_touched_by(&self, name: &str) -> bool {
        match self {
            Self::Unknown => true,
            // Può cambiare anche una cartella che lo contiene, se al suo posto arriva un collegamento.
            Self::WorkTree(place) => {
                let mut pairs = parts(place).zip(parts(name));
                pairs.all(|(known, other)| may_be_same(known, other))
            }
        }
    }
}

/// Percorso completo, anche se l'ultima parte non esiste.
fn real(path: &Path) -> Option<PathBuf> {
    let mut missing = Vec::new();
    for folder in path.ancestors() {
        if let Ok(real) = std::fs::canonicalize(folder) {
            return Some(
                missing
                    .iter()
                    .rev()
                    .fold(real, |place, name| place.join(name)),
            );
        }
        missing.push(folder.file_name()?);
    }
    None
}

/// Nome di un file di lavoro. Niente se il percorso porta altrove, o fra i dati di git.
fn name_in_work_tree(repository: &RepositoryLayout, real: &Path) -> Option<String> {
    let known = |folder: &Path| std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned());
    let is_of_git = [repository.git_dir(), repository.common_dir()]
        .iter()
        .any(|folder| real.starts_with(known(folder)));
    if is_of_git {
        return None;
    }
    let name = real.strip_prefix(known(repository.root())).ok()?;
    Some(name.to_string_lossy().replace('\\', "/"))
}

fn parts(name: &str) -> impl Iterator<Item = &str> {
    name.split(['/', '\\']).filter(|part| !part.is_empty())
}

/// Vero se per un sistema due nomi possono essere lo stesso. Conta anche ciò che vale altrove: un file in più
/// lascia solo spenti degli hook.
fn may_be_same(known: &str, other: &str) -> bool {
    is_short(known)
        || is_short(other)
        || plain(known) == plain(other)
        || (!known.is_ascii() && unaccented(known) == unaccented(other))
}

/// Solo le lettere che si scrivono in un modo solo: `é` può anche essere una `e` seguita dal suo accento.
fn unaccented(name: &str) -> String {
    let name = plain(name);
    let mut letters = name.chars().peekable();
    let mut found = String::new();
    while let Some(letter) = letters.next() {
        let accent = letters.next_if(|next| ACCENTS.contains(next));
        if letter.is_ascii() && accent.is_none() {
            found.push(letter);
        }
    }
    found
}

/// Senza le differenze che i sistemi non vedono: maiuscole, caratteri invisibili, punti e spazi alla fine.
fn plain(name: &str) -> String {
    let name = name.split(':').next().unwrap_or(name);
    let is_visible = |letter: &char| !IGNORED.iter().any(|range| range.contains(letter));
    let letters = name.trim_end_matches(['.', ' ']).chars().filter(is_visible);
    let letters = letters.flat_map(char::to_uppercase);
    letters.flat_map(char::to_lowercase).collect()
}

/// `GITHOO~1` è il nome che Windows dà a `.githooks` per i programmi più vecchi.
fn is_short(name: &str) -> bool {
    let (base, extension) = name.split_once('.').unwrap_or((name, ""));
    let number = base.rsplit_once('~').map_or("", |(_, number)| number);
    let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    is_number && base.chars().count() <= 8 && extension.chars().count() <= 3
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use talea_core::RepositoryLayout;

    use super::SourcePlace;

    #[test]
    fn names_that_may_be_the_same_are_recognised() {
        let hooks = SourcePlace::WorkTree("tools/hooks".to_owned());
        for name in [
            "tools/hooks/pre-commit",
            "Tools/HOOKS/pre-commit",
            "TOOLS~1/hooks/pre-commit",
            "tool\u{17f}/hoo\u{212a}s/pre-commit",
            "too\u{200c}ls/hooks/pre-commit",
            "tools./hooks /pre-commit",
            "tools/hooks::$INDEX_ALLOCATION/pre-commit",
            // Al posto della cartella può arrivare un collegamento.
            "tools/hooks",
            "tools",
        ] {
            assert!(hooks.is_touched_by(name), "{name}");
        }
        for name in [
            "tools/other/pre-commit",
            "hooks/pre-commit",
            "README.md",
            "città/hooks/pre-commit",
            "документы",
            "notes~",
            "~$draft.docx",
        ] {
            assert!(!hooks.is_touched_by(name), "{name}");
        }
        let accented = SourcePlace::WorkTree("perché".to_owned());
        assert!(accented.is_touched_by("perche\u{301}/pre-commit"));
        // Il nome abbreviato può essere quello scelto dal repository, per una cartella che ancora non c'è.
        let short = SourcePlace::WorkTree("GITHOO~1".to_owned());
        assert!(short.is_touched_by(".githooks/pre-commit"));
        assert!(SourcePlace::WorkTree("SHARED~1.CON".to_owned()).is_touched_by("shared.config"));
        // Gli hook possono trovarsi accanto a tutto il resto.
        assert!(SourcePlace::WorkTree(String::new()).is_touched_by("anything"));
        assert!(SourcePlace::Unknown.is_touched_by("anything"));
    }

    #[test]
    fn links_are_followed_only_where_they_cannot_change() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("work");
        let git_dir = root.join(".git");
        for name in [".git", "tools/hooks", "elsewhere"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
        }
        let repository = RepositoryLayout::WorkTree {
            work_tree: root.clone(),
            git_dir: git_dir.clone(),
            common_dir: git_dir.clone(),
        };
        let place_of = |path: &str| SourcePlace::of(&repository, &root.join(path));
        let inside = |name: &str| Some(SourcePlace::WorkTree(name.to_owned()));
        assert_eq!(place_of(".git/hooks"), None);
        assert_eq!(place_of("../other"), None);
        assert_eq!(place_of("tools/hooks"), inside("tools/hooks"));
        assert_eq!(place_of("not/yet/here"), inside("not/yet/here"));

        let make = |target: &Path, name: &str| talea_testkit::link_folder(target, &root.join(name));
        make(&root.join("tools/hooks"), ".git/hooks");
        assert_eq!(place_of(".git/hooks"), inside("tools/hooks"));
        assert_eq!(
            place_of(".git/hooks/pre-commit"),
            inside("tools/hooks/pre-commit")
        );
        // Un collegamento fra i file di lavoro può portare altrove già dal prossimo commit.
        make(&root.join("elsewhere"), "linked");
        assert_eq!(place_of("linked"), Some(SourcePlace::Unknown));
        make(&root.join("linked"), ".git/indirect");
        assert_eq!(place_of(".git/indirect"), Some(SourcePlace::Unknown));
        make(&root.join("missing"), ".git/dangling");
        assert_eq!(place_of(".git/dangling"), inside("missing"));
    }
}
