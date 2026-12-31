//! Quando sono stati scritti dei file di lavoro, per accorgersi senza rileggerli che qualcuno li ha cambiati.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamps(BTreeMap<RepositoryPath, Stamp>);

/// Data dell'ultima modifica e dimensione. Manca se manca il file.
pub type Stamp = Option<(SystemTime, u64)>;

impl Stamps {
    /// Da prendere prima di leggere i file: ciò che cambia dopo si nota.
    pub fn of<'a>(
        repository: &RepositoryLayout,
        files: impl IntoIterator<Item = &'a RepositoryPath>,
    ) -> Self {
        let files = files.into_iter();
        let place = |path: &RepositoryPath| repository.root().join(path.as_str());
        let stamps = files.map(|path| (path.clone(), read_stamp(&place(path))));
        Self(stamps.collect())
    }

    /// Di un file solo, scritto in quel momento.
    pub fn one(path: RepositoryPath, stamp: Stamp) -> Self {
        Self([(path, stamp)].into())
    }

    /// Vero se nessuno dei file indicati è stato salvato da allora. Quelli che non si conoscono non contano.
    pub fn are_current(&self, repository: &RepositoryLayout, files: &ChosenFiles) -> bool {
        files.iter().all(|path| self.is_current(repository, path))
    }

    /// Come [`Self::are_current`], per tutti quelli che si conoscono.
    pub fn are_all_current(&self, repository: &RepositoryLayout) -> bool {
        self.0.keys().all(|path| self.is_current(repository, path))
    }

    /// Come [`Self::are_current`], per un file solo.
    pub fn is_current(&self, repository: &RepositoryLayout, path: &RepositoryPath) -> bool {
        let file = repository.root().join(path.as_str());
        let known = self.0.get(path);
        known.is_none_or(|known| !is_saved_since(&file, *known))
    }

    pub fn knows(&self, path: &RepositoryPath) -> bool {
        self.0.contains_key(path)
    }

    pub fn of_file(&self, path: &RepositoryPath) -> Stamp {
        self.0.get(path).copied().flatten()
    }
}

/// Vero se nel file c'è qualcosa di più nuovo. Se manca non c'è nulla da perdere, e può averlo tolto Talea: dove il
/// sistema non distingue le maiuscole due nomi possono essere lo stesso file.
pub fn is_saved_since(file: &Path, seen: Stamp) -> bool {
    let now = read_stamp(file);
    now.is_some() && now != seen
}

pub fn read_stamp(file: &Path) -> Stamp {
    let found = file.symlink_metadata().ok()?;
    Some((found.modified().ok()?, found.len()))
}
