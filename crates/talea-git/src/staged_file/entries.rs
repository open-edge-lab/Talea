//! Voci dello stage, come le elenca `git ls-files`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::registered::Registered;
use crate::runner::Git;

const LIST: &str = "ls-files";

/// Numero di una voce senza conflitti. Le versioni di un file in conflitto sono tre: quella di partenza,
/// la nostra e la loro.
pub const SETTLED: u8 = 0;
pub const BASE: u8 = 1;
pub const OURS: u8 = 2;
pub const THEIRS: u8 = 3;

/// Modo con cui git registra un submodule, che è già una cartella a sé.
pub const SUBMODULE: &str = "160000";

/// Voce dello stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub mode: String,
    pub object: ObjectId,
    pub version: u8,
}

impl Entry {
    pub fn of(registered: &Registered, version: u8) -> Self {
        Self {
            mode: registered.mode.clone(),
            object: registered.object,
            version,
        }
    }

    pub fn registered(&self) -> Registered {
        Registered {
            mode: self.mode.clone(),
            object: self.object,
        }
    }

    /// Come va scritta per rimetterla nello stage.
    pub fn describe(&self, path: &RepositoryPath) -> String {
        let Self {
            mode,
            object,
            version,
        } = self;
        format!("{mode} {object} {version}\t{path}\0")
    }
}

/// Voci di un elenco dello stage, per file. Senza nomi, o se sono molti, quelle di tutti i file.
pub async fn read_entries(
    git: &Git,
    repository: &RepositoryLayout,
    list: &str,
    names: &[&str],
) -> Result<BTreeMap<String, Vec<Entry>>, GitError> {
    let reading = git.reading(repository, LIST, [list, "-z", "--"]);
    parse(&reading.among(names).output().await?)
}

/// Come [`read_entries`], per le voci di uno stage a parte.
pub async fn read_entries_in(
    git: &Git,
    repository: &RepositoryLayout,
    stage: &Path,
    names: &[&str],
) -> Result<BTreeMap<String, Vec<Entry>>, GitError> {
    let reading = git.reading(repository, LIST, ["--stage", "-z", "--"]);
    parse(&reading.among(names).with_stage(stage).output().await?)
}

/// Fra i file indicati, quelli che per uno stage a parte sono dei submodule.
pub async fn read_submodules_in(
    git: &Git,
    repository: &RepositoryLayout,
    stage: &Path,
    names: &[&str],
) -> Result<BTreeSet<String>, GitError> {
    let entries = read_entries_in(git, repository, stage, names).await?;
    let is_submodule = |entry: &Entry| entry.mode == SUBMODULE;
    let submodules = entries.into_iter();
    let submodules = submodules.filter(|(_, entries)| entries.iter().any(is_submodule));
    Ok(submodules.map(|(path, _)| path).collect())
}

fn parse(output: &[u8]) -> Result<BTreeMap<String, Vec<Entry>>, GitError> {
    let output = String::from_utf8_lossy(output);
    let mut entries: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for line in output.split_terminator('\0') {
        let (path, entry) = parse_entry(line).ok_or_else(|| GitError::InvalidOutput {
            command: LIST,
            reason: format!("unexpected entry {line:?}"),
        })?;
        entries.entry(path.to_owned()).or_default().push(entry);
    }
    Ok(entries)
}

/// `<modo> <oggetto> <versione>`, un tab e il percorso.
fn parse_entry(line: &str) -> Option<(&str, Entry)> {
    let (description, path) = line.split_once('\t')?;
    let mut fields = description.split(' ');
    let mode = fields.next()?.to_owned();
    let object = ObjectId::parse(fields.next()?)?;
    let version = fields.next()?.parse().ok()?;
    let entry = Entry {
        mode,
        object,
        version,
    };
    Some((path, entry))
}
