//! Quali file hanno delle modifiche locali.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ChosenFiles, ErrorCode, FileChange, OperationError, RepositoryPath, WorkTreeStatus,
};

/// File di cui lo stage conosce solo il nome (`git add -N`).
pub fn announced_files(unstaged: &[FileChange]) -> BTreeSet<&str> {
    let announced = unstaged.iter().filter(|file| {
        matches!(
            file.change,
            ChangeKind::Added | ChangeKind::Renamed { .. } | ChangeKind::Copied { .. }
        )
    });
    announced.map(|file| file.path.as_str()).collect()
}

/// Nomi dei file con modifiche locali, divisi fra quelli che git conosce e quelli nuovi. Un file
/// rinominato ne ha due.
#[derive(Debug, Default)]
pub struct ChangedFiles<'a> {
    pub tracked: BTreeSet<&'a str>,
    pub new: BTreeSet<&'a str>,
}

impl<'a> ChangedFiles<'a> {
    pub fn of(status: &'a WorkTreeStatus) -> Self {
        let changes = status.staged.iter().chain(&status.unstaged);
        let names = changes.flat_map(|file| {
            let previous = match &file.change {
                ChangeKind::Renamed { from } => Some(from.as_str()),
                _ => None,
            };
            previous.into_iter().chain([file.path.as_str()])
        });
        let conflicted = status.conflicted.iter().map(|file| file.path.as_str());
        let tracked: BTreeSet<_> = names.chain(conflicted).collect();
        let new = status.untracked.iter().map(String::as_str);
        // Una cartella è un altro repository. Un file tolto dallo stage e ancora sul disco compare anche
        // fra i nuovi.
        let new = new.filter(|name| !name.ends_with('/') && !tracked.contains(name));
        Self {
            new: new.collect(),
            tracked,
        }
    }

    pub fn all(&self) -> BTreeSet<&'a str> {
        &self.tracked | &self.new
    }
}

/// Niente se non ci sono nomi.
pub fn choose<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Result<Option<ChosenFiles>, OperationError> {
    Ok(ChosenFiles::try_from(parse_all(names)?).ok())
}

/// I nomi arrivano da git: uno che porta fuori dal repository non è un file da toccare.
pub fn parse_all<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<RepositoryPath>, OperationError> {
    let names = names.into_iter();
    names
        .map(|name| {
            RepositoryPath::parse(name).ok_or_else(|| {
                let detail = format!("{name:?} is not a file of the repository");
                OperationError::new(ErrorCode::FilesChanged, detail)
            })
        })
        .collect()
}
