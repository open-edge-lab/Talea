//! Fiducia che l'utente ha dato a un repository.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use talea_core::{FilterCommand, RepositoryLayout};

use super::milliseconds;

/// Comandi scelti da un repository, per nome dell'impostazione.
pub type ChosenCommands = BTreeMap<String, String>;

/// Fra i comandi che potrebbero partire, quelli scelti dal repository: gli altri li ha già scelti
/// l'utente.
pub fn chosen_by_repository(commands: &[FilterCommand]) -> ChosenCommands {
    let chosen = commands.iter().filter(|command| command.is_from_repository);
    chosen
        .map(|command| (command.setting.clone(), command.command.clone()))
        .collect()
}

/// Repository di cui l'utente si fida, con i comandi che ha visto quando lo ha deciso.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TrustedRepository {
    place: TrustedPlace,
    commands: ChosenCommands,
}

/// Cartella a cui vale la fiducia. Un altro repository messo allo stesso posto non la eredita, e
/// nemmeno un'altra cartella di lavoro che si serve degli stessi dati di git: i comandi possono avviare
/// programmi che stanno fra i file di lavoro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TrustedPlace {
    root: PathBuf,
    /// Cartella con i dati di git, e ciò che la distingue da un'altra con lo stesso nome.
    common_dir: PathBuf,
    /// In millisecondi dal 1970. Non tutti i sistemi la ricordano.
    created_at: Option<i64>,
    /// Numero con cui la conosce il disco, sui sistemi derivati da Unix.
    inode: Option<u64>,
}

impl TrustedPlace {
    /// Manca se non c'è modo di distinguere la cartella da un'altra: allora non ci si può fidare.
    pub fn of(layout: &RepositoryLayout) -> Option<Self> {
        let common_dir = layout.common_dir().to_owned();
        let folder = std::fs::metadata(&common_dir).ok()?;
        let created_at = folder.created().ok().and_then(milliseconds);
        #[cfg(unix)]
        let inode = Some(std::os::unix::fs::MetadataExt::ino(&folder));
        #[cfg(not(unix))]
        let inode = None;
        (created_at.is_some() || inode.is_some()).then(|| Self {
            root: layout.root().to_owned(),
            common_dir,
            created_at,
            inode,
        })
    }
}

impl TrustedRepository {
    pub fn new(place: TrustedPlace, commands: ChosenCommands) -> Self {
        Self { place, commands }
    }

    pub fn is_at(&self, place: &TrustedPlace) -> bool {
        self.place == *place
    }

    pub fn commands(&self) -> &ChosenCommands {
        &self.commands
    }
}
