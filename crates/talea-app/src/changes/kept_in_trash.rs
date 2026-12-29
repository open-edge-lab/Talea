//! File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
//!
//! L'utente lo saprà quando l'operazione è finita. Nel frattempo può essersi fermata sui conflitti, e Talea può essersi
//! chiusa: l'elenco sta fra i dati di git, e quasi sempre non c'è.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use talea_core::{RepositoryLayout, RepositoryPath};
use talea_git::SavedFiles;
use tempfile::NamedTempFile;

const NAME: &str = "talea-kept-in-trash";

/// Più di così non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 1024 * 1024;

/// Fra un nome e l'altro. È il solo carattere che nessun sistema ammette in un nome.
const SEPARATOR: &str = "\0";

#[derive(Debug, Clone, Copy)]
pub struct KeptInTrash<'a>(&'a RepositoryLayout);

impl<'a> KeptInTrash<'a> {
    pub fn of(layout: &'a RepositoryLayout) -> Self {
        Self(layout)
    }

    pub fn names(self) -> BTreeSet<String> {
        let Ok(file) = File::open(self.place()) else {
            return BTreeSet::new();
        };
        let mut text = String::new();
        if file.take(LONGEST_BYTES).read_to_string(&mut text).is_err() {
            return BTreeSet::new();
        }
        let names = text.split_terminator(SEPARATOR);
        let names = names.filter_map(RepositoryPath::parse);
        names.map(|path| path.to_string()).collect()
    }

    pub fn add(self, files: impl IntoIterator<Item = String>) {
        let mut names = self.names();
        names.extend(files);
        self.write(&names);
    }

    /// Da dire una volta sola.
    pub fn take(self) -> Vec<String> {
        let names = self.names();
        self.write(&BTreeSet::new());
        names.into_iter().collect()
    }

    /// Dimentica quelli aggiunti dopo aver letto `known`: ne parlerebbe un'altra operazione, che non c'entra.
    pub fn keep_only(self, known: &BTreeSet<String>) {
        let mut names = self.names();
        names.retain(|name| known.contains(name));
        self.write(&names);
    }

    /// Questi sono tornati identici: all'utente non manca nulla.
    pub fn forget(self, files: &SavedFiles) {
        let back = files.names();
        let mut names = self.names();
        names.retain(|name| !back.contains(name));
        self.write(&names);
    }

    fn write(self, names: &BTreeSet<String>) {
        if let Err(error) = self.try_to_write(names) {
            tracing::warn!(%error, "the list of the files in the trash was not updated");
        }
    }

    fn try_to_write(self, names: &BTreeSet<String>) -> io::Result<()> {
        // Quasi sempre non c'è, e non deve esserci.
        if *names == self.names() {
            return Ok(());
        }
        #[cfg(test)]
        talea_git::faults::before_writing()?;
        if names.is_empty() {
            return std::fs::remove_file(self.place());
        }
        let mut file = NamedTempFile::new_in(self.0.git_dir())?;
        for name in names {
            write!(file, "{name}{SEPARATOR}")?;
        }
        // Sostituisce il file, senza scriverci dentro: potrebbe essere un collegamento.
        file.persist(self.place())?;
        Ok(())
    }

    fn place(self) -> PathBuf {
        self.0.git_dir().join(NAME)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use talea_core::RepositoryLayout;

    use super::KeptInTrash;

    #[test]
    fn names_are_told_once_even_after_closing() {
        let folder = tempfile::tempdir().unwrap();
        let layout = RepositoryLayout::Bare {
            git_dir: folder.path().to_owned(),
        };
        let kept = KeptInTrash::of(&layout);
        assert_eq!(kept.take(), Vec::<String>::new());
        kept.add(["b.nb".to_owned(), "a b.nb".to_owned()]);
        let known = kept.names();
        kept.add(["later.nb".to_owned()]);
        kept.keep_only(&known);
        assert_eq!(kept.take(), ["a b.nb", "b.nb"]);
        assert_eq!(kept.names(), BTreeSet::new());
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }
}
