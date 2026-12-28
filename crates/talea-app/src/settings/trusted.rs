//! Fiducia che l'utente ha dato a un repository.

use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use data_encoding::HEXLOWER;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use talea_core::{OperationError, Program, RepositoryLayout};
use talea_git::Consent;

use super::{Settings, milliseconds};

impl Settings {
    /// Programmi per cui l'utente si fida di un repository, o `None` se non si fida.
    pub(crate) async fn approvals(
        &self,
        layout: &RepositoryLayout,
    ) -> Result<Option<Approvals>, OperationError> {
        let layout = layout.clone();
        self.read(move |stored| {
            let place = TrustedPlace::of(&layout)?;
            let mut known = stored.trusted_repositories.iter();
            let trusted = known.find(|repository| repository.is_at(&place))?;
            Some(trusted.approvals().clone())
        })
        .await
    }

    pub(crate) async fn trust(
        &self,
        layout: &RepositoryLayout,
        approvals: Approvals,
    ) -> Result<(), OperationError> {
        let layout = layout.clone();
        self.change(move |stored| {
            let Some(place) = TrustedPlace::of(&layout) else {
                return Err(io::Error::other(
                    "the repository cannot be told apart from another one",
                ));
            };
            let trusted = &mut stored.trusted_repositories;
            let known = trusted.iter_mut().find(|known| known.is_at(&place));
            if let Some(known) = known {
                known.approve(approvals);
            } else {
                let mut new = TrustedRepository::new(place);
                new.approve(approvals);
                trusted.push(new);
            }
            Ok(())
        })
        .await
    }

    pub(crate) async fn distrust(&self, layout: &RepositoryLayout) -> Result<(), OperationError> {
        let layout = layout.clone();
        self.change(move |stored| {
            let place = TrustedPlace::of(&layout);
            let trusted = &mut stored.trusted_repositories;
            trusted.retain(|known| !place.as_ref().is_some_and(|place| known.is_at(place)));
            Ok(())
        })
        .await
    }
}

/// Ciò che il repository può avviare, riconosciuto dall'impronta: di un hook conta anche il contenuto, perché con un
/// altro è un altro programma. Fra i comandi e le impostazioni può esserci un token, che in questo file non deve
/// finire.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Approvals(BTreeSet<String>);

impl Approvals {
    /// Fra i programmi che potrebbero partire, quelli scelti dal repository: gli altri li ha già scelti
    /// l'utente.
    pub fn needed_for(programs: &[Program]) -> Self {
        let chosen = programs.iter().filter(|program| program.is_from_repository);
        Self(chosen.map(fingerprint).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Vero se comprende tutto ciò che serve.
    pub fn cover(&self, needed: &Self) -> bool {
        needed.0.is_subset(&self.0)
    }

    fn add(&mut self, others: Self) {
        self.0.extend(others.0);
    }
}

fn fingerprint(program: &Program) -> String {
    let version = program.version.as_deref().unwrap_or_default();
    let mut hasher = Sha256::new();
    // La lunghezza separa i pezzi: due programmi diversi non danno mai lo stesso testo.
    for part in [&program.origin, &program.command, version] {
        hasher.update(part.len().to_le_bytes());
        hasher.update(part);
    }
    HEXLOWER.encode(&hasher.finalize())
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
    /// Manca in ciò che hanno scritto le versioni prima della 0.3.0, che conservavano i comandi: si torna a chiedere.
    #[serde(default)]
    approved: Approvals,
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
        let approved = Approvals::default();
        Self { place, approved }
    }

    pub fn is_at(&self, place: &TrustedPlace) -> bool {
        self.place == *place
    }

    pub fn approve(&mut self, approvals: Approvals) {
        self.approved.add(approvals);
    }

    pub fn approvals(&self) -> &Approvals {
        &self.approved
    }
}
