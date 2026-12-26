//! Fiducia che l'utente ha dato a un repository.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use talea_core::{Program, RepositoryLayout};

use super::milliseconds;

/// Programmi scelti da un repository: che cosa li indica, e il comando.
pub type ChosenPrograms = BTreeMap<String, String>;

/// Fra i programmi che potrebbero partire, quelli scelti dal repository: gli altri li ha già scelti
/// l'utente.
pub fn chosen_by_repository(programs: &[Program]) -> ChosenPrograms {
    let mut chosen = ChosenPrograms::new();
    for program in programs.iter().filter(|program| program.is_from_repository) {
        chosen
            .entry(program.origin.clone())
            // Di un'impostazione ripetuta contano tutti i valori.
            .and_modify(|known| {
                known.push('\n');
                known.push_str(&program.command);
            })
            .or_insert_with(|| program.command.clone());
    }
    chosen
}

/// Repository di cui l'utente si fida, con i programmi che ha visto quando lo ha deciso.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TrustedRepository {
    place: TrustedPlace,
    /// Fino alla 0.1.0 erano solo i comandi dei filtri.
    #[serde(alias = "commands")]
    programs: ChosenPrograms,
}

/// Cartella a cui vale la fiducia. Un altro repository messo allo stesso posto non la eredita, e
/// nemmeno un'altra cartella di lavoro che si serve degli stessi dati di git: i programmi possono stare
/// fra i file di lavoro.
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
    pub fn new(place: TrustedPlace, programs: ChosenPrograms) -> Self {
        Self { place, programs }
    }

    pub fn is_at(&self, place: &TrustedPlace) -> bool {
        self.place == *place
    }

    pub fn programs(&self) -> &ChosenPrograms {
        &self.programs
    }
}
