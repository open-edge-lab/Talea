//! Fiducia che l'utente ha dato a un repository.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use talea_core::{Program, RepositoryLayout};
use talea_git::Consent;

use super::milliseconds;

/// Ciò che il repository può avviare: che cosa lo indica, e i comandi. Un hook si riconosce anche dal
/// contenuto: con un altro è un altro programma.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Approvals(BTreeMap<String, BTreeSet<String>>);

impl Approvals {
    /// Fra i programmi che potrebbero partire, quelli scelti dal repository: gli altri li ha già scelti
    /// l'utente.
    pub fn needed_for(programs: &[Program]) -> Self {
        let mut needed = Self::default();
        for program in programs.iter().filter(|program| program.is_from_repository) {
            let mut command = program.command.clone();
            if let Some(version) = &program.version {
                command = format!("{command}\n{version}");
            }
            let commands = needed.0.entry(program.origin.clone()).or_default();
            commands.insert(command);
        }
        needed
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Vero se comprende tutto ciò che serve.
    pub fn cover(&self, needed: &Self) -> bool {
        needed.0.iter().all(|(origin, commands)| {
            let known = self.0.get(origin);
            known.is_some_and(|known| commands.is_subset(known))
        })
    }

    fn add(&mut self, others: Self) {
        for (origin, commands) in others.0 {
            self.0.entry(origin).or_default().extend(commands);
        }
    }
}

impl Consent for Approvals {
    fn covers(&self, programs: &[Program]) -> bool {
        self.cover(&Self::needed_for(programs))
    }
}

/// Repository di cui l'utente si fida, con i programmi che ha visto. Quelli approvati in momenti diversi
/// valgono tutti: due branch possono avere hook diversi, e non si chiede a ogni passaggio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TrustedRepository {
    place: TrustedPlace,
    /// Manca in ciò che ha scritto la 0.1.0, che conosceva solo i filtri: si torna a chiedere.
    #[serde(default)]
    approvals: Approvals,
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
    /// Numero con cui la conosce il disco. La data non basta: Windows dà quella di prima a una cartella messa al
    /// posto di un'altra entro pochi secondi.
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
        #[cfg(windows)]
        let inode = winapi_util::Handle::from_path_any(&common_dir)
            .and_then(|folder| winapi_util::file::information(&folder))
            .map(|folder| folder.file_index())
            .ok();
        (created_at.is_some() || inode.is_some()).then(|| Self {
            root: layout.root().to_owned(),
            common_dir,
            created_at,
            inode,
        })
    }
}

impl TrustedRepository {
    pub fn new(place: TrustedPlace) -> Self {
        let approvals = Approvals::default();
        Self { place, approvals }
    }

    pub fn is_at(&self, place: &TrustedPlace) -> bool {
        self.place == *place
    }

    pub fn approve(&mut self, approvals: Approvals) {
        self.approvals.add(approvals);
    }

    pub fn approvals(&self) -> &Approvals {
        &self.approvals
    }
}
