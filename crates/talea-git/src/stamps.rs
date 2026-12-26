//! Quando sono stati scritti dei file di lavoro, per accorgersi senza rileggerli che qualcuno li ha cambiati.

use std::collections::BTreeMap;
use std::time::SystemTime;

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamps(BTreeMap<RepositoryPath, Option<Stamp>>);

/// Data dell'ultima modifica e dimensione. Manca se manca il file.
type Stamp = (SystemTime, u64);

impl Stamps {
    /// Da prendere prima di leggere i file: ciò che cambia dopo si nota.
    pub fn of<'a>(
        repository: &RepositoryLayout,
        files: impl IntoIterator<Item = &'a RepositoryPath>,
    ) -> Self {
        let files = files.into_iter();
        let stamps = files.map(|path| (path.clone(), read_stamp(repository, path)));
        Self(stamps.collect())
    }

    /// Vero se nessuno dei file indicati è cambiato da allora. Quelli che non si conoscono non contano.
    pub fn are_current(&self, repository: &RepositoryLayout, files: &ChosenFiles) -> bool {
        files.iter().all(|path| {
            let known = self.0.get(path);
            known.is_none_or(|known| *known == read_stamp(repository, path))
        })
    }
}

fn read_stamp(repository: &RepositoryLayout, path: &RepositoryPath) -> Option<Stamp> {
    let file = repository.root().join(path.as_str());
    let found = file.symlink_metadata().ok()?;
    Some((found.modified().ok()?, found.len()))
}
