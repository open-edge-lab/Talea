//! File di lavoro da cui dipende che cosa può partire: gli hook, se il repository li tiene lì, e le
//! impostazioni che include.
//!
//! Cambiano passando a un altro commit, riprendendo uno stash o scartando delle modifiche. Ciò che arriva
//! così non lo ha ancora visto nessuno, ma git lo userebbe già alla fine dello stesso comando.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;

use super::places::SourcePlace;

/// Un file più grande di così non si ricorda: è come se fosse sempre cambiato.
const LARGEST_KNOWN_BYTES: u64 = 1024 * 1024;

/// Da dove il repository prende i suoi programmi, per la parte che i file di lavoro possono cambiare. Quasi
/// sempre è vuoto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramSources {
    pub hooks: Vec<SourcePlace>,
    /// File di impostazioni inclusi, anche se non esistono ancora.
    pub settings: Vec<SourcePlace>,
    /// Vero se per le unioni git può servirsi di altri comandi, che rileggono le impostazioni a metà del
    /// lavoro.
    pub are_merges_delegated: bool,
}

/// Che cosa può essere cambiato, di ciò da cui dipendono i programmi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Affected {
    pub hooks: bool,
    pub settings: bool,
}

impl ProgramSources {
    /// Vero se scrivendo dei file di lavoro possono cambiare.
    pub fn can_change(&self) -> bool {
        !self.hooks.is_empty() || !self.settings.is_empty()
    }

    /// Che cosa cambia scrivendo questi file, o potrebbe cambiare.
    pub fn affected_by<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Affected {
        let mut affected = Affected {
            hooks: false,
            settings: false,
        };
        let is_among =
            |places: &[SourcePlace], name| places.iter().any(|place| place.is_touched_by(name));
        for name in names {
            affected.hooks |= is_among(&self.hooks, name);
            affected.settings |= is_among(&self.settings, name);
        }
        affected
    }

    /// Che cosa può cambiare quando non si sa quali file arrivino.
    pub fn affected_by_anything(&self) -> Affected {
        Affected {
            hooks: !self.hooks.is_empty(),
            settings: !self.settings.is_empty(),
        }
    }

    /// Com'è adesso ciò da cui dipendono. Niente se non si riesce a saperlo.
    pub fn picture(&self, repository: &RepositoryLayout) -> Option<Picture> {
        let mut files = BTreeMap::new();
        for place in self.hooks.iter().chain(&self.settings) {
            let SourcePlace::WorkTree(name) = place else {
                return None;
            };
            let place = repository.root().join(name);
            if place.is_dir() {
                for entry in place.read_dir().ok()? {
                    let file = entry.ok()?.path();
                    let content = content_of(&file)?;
                    files.insert(file, content);
                }
            } else {
                let content = content_of(&place)?;
                files.insert(place, content);
            }
        }
        Some(Picture(files))
    }
}

/// Contenuto dei file da cui dipendono i programmi. Serve solo per accorgersi che è cambiato.
#[derive(Debug, PartialEq, Eq)]
pub struct Picture(BTreeMap<PathBuf, Vec<u8>>);

/// Vuoto se il file manca. Niente se c'è, ma non si riesce a leggerlo.
fn content_of(file: &Path) -> Option<Vec<u8>> {
    let found = match file.metadata() {
        Ok(found) if found.is_file() => found,
        _ => return Some(Vec::new()),
    };
    if found.len() > LARGEST_KNOWN_BYTES {
        return None;
    }
    let mut content = std::fs::read(file).ok()?;
    // Un file vuoto non è un file che manca.
    content.push(b'\n');
    // Per git è un hook solo se si può eseguire.
    #[cfg(unix)]
    content.extend(std::os::unix::fs::PermissionsExt::mode(&found.permissions()).to_le_bytes());
    Some(content)
}

#[cfg(test)]
mod tests {
    use talea_core::RepositoryLayout;

    use super::{ProgramSources, SourcePlace};

    #[test]
    fn a_picture_changes_with_the_files() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let repository = RepositoryLayout::WorkTree {
            work_tree: root.to_owned(),
            git_dir: root.join(".git"),
            common_dir: root.join(".git"),
        };
        let place = |name: &str| SourcePlace::WorkTree(name.to_owned());
        let sources = ProgramSources {
            hooks: vec![place("hooks")],
            settings: vec![place("shared.config")],
            are_merges_delegated: false,
        };
        let picture = || sources.picture(&repository).unwrap();
        let nothing = picture();
        std::fs::write(root.join("shared.config"), "").unwrap();
        let empty = picture();
        assert_ne!(empty, nothing);
        std::fs::create_dir(root.join("hooks")).unwrap();
        std::fs::write(root.join("hooks/pre-commit"), "one").unwrap();
        let one = picture();
        assert_ne!(one, empty);
        std::fs::write(root.join("hooks/pre-commit"), "two").unwrap();
        let two = picture();
        assert_ne!(two, one);
        std::fs::write(root.join("README.md"), "").unwrap();
        assert_eq!(picture(), two);
        let unknown = ProgramSources {
            hooks: vec![SourcePlace::Unknown],
            ..ProgramSources::default()
        };
        assert_eq!(unknown.picture(&repository), None);
    }
}
