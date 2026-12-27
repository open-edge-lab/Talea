//! Preferenze dell'utente, condivise fra la finestra e il servizio web.
//!
//! Stanno in un file che due processi possono cambiare nello stesso momento: ogni modifica lo tiene
//! riservato, lo rilegge e lo riscrive per intero.

mod trusted;

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use talea_core::{ErrorCode, OperationError, Repository, RepositoryLayout};
use tempfile::NamedTempFile;

pub(crate) use self::trusted::Approvals;
use self::trusted::{TrustedPlace, TrustedRepository};
use crate::editor::KnownEditor;

const FILE: &str = "settings.json";
const LOCK: &str = "settings.lock";
/// Dove finisce un file che non si riesce a interpretare, per poterlo recuperare a mano.
const INVALID: &str = "settings.invalid.json";

/// Quanti repository recenti si ricordano.
const MOST_RECENT: usize = 20;
const MOST_CONNECTED: usize = 200;

/// Repository aperto di recente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecentRepository {
    /// Cartella con cui riaprirlo.
    pub path: String,
    pub name: String,
    /// Secondi dal 1970.
    pub opened_at: i64,
}

/// Repository che l'utente ha già collegato a un remoto: da qui in poi Talea può chiedergli da sé se c'è qualcosa di
/// nuovo. Se l'indirizzo cambia bisogna ricominciare.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ConnectedRepository {
    path: String,
    url: String,
}

/// Contenuto del file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Stored {
    /// Dal più recente.
    recent: Vec<RecentRepository>,
    trusted_repositories: Vec<TrustedRepository>,
    /// Dal più recente.
    connected: Vec<ConnectedRepository>,
    /// Editor per i file in conflitto. È un testo perché una versione più nuova di Talea può conoscerne
    /// altri.
    #[serde(skip_serializing_if = "Option::is_none")]
    editor: Option<Value>,
    /// Voci di una versione più nuova di Talea: si conservano come sono.
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

/// Accesso alle preferenze. Le copie condividono lo stesso contenuto.
#[derive(Debug, Clone)]
pub struct Settings(Arc<Storage>);

#[derive(Debug)]
enum Storage {
    Folder(PathBuf),
    Memory(Mutex<Stored>),
}

impl Settings {
    pub fn in_folder(folder: PathBuf) -> Self {
        Self(Arc::new(Storage::Folder(folder)))
    }

    /// Preferenze che durano quanto il processo, per chi non vuole lasciare tracce sul disco.
    pub fn forgetful() -> Self {
        Self(Arc::new(Storage::Memory(Mutex::default())))
    }

    /// Repository aperti di recente, dall'ultimo.
    pub(crate) async fn recent(&self) -> Result<Vec<RecentRepository>, OperationError> {
        self.read(|stored| stored.recent.clone()).await
    }

    pub(crate) async fn remember(&self, repository: &Repository) -> Result<(), OperationError> {
        let opened = RecentRepository {
            path: repository.layout.root().to_string_lossy().into_owned(),
            name: repository.name.clone(),
            opened_at: milliseconds(SystemTime::now()).unwrap_or_default() / 1000,
        };
        self.change(move |stored| {
            stored.recent.retain(|known| known.path != opened.path);
            stored.recent.insert(0, opened);
            stored.recent.truncate(MOST_RECENT);
            Ok(())
        })
        .await
    }

    pub(crate) async fn forget(&self, path: String) -> Result<(), OperationError> {
        self.change(move |stored| {
            stored.recent.retain(|known| known.path != path);
            Ok(())
        })
        .await
    }

    /// Vero se l'utente ha già usato questo remoto.
    pub(crate) async fn is_connected(
        &self,
        layout: &RepositoryLayout,
        url: &str,
    ) -> Result<bool, OperationError> {
        let asked = ConnectedRepository::new(layout, url);
        self.read(move |stored| stored.connected.contains(&asked))
            .await
    }

    pub(crate) async fn remember_connection(
        &self,
        layout: &RepositoryLayout,
        url: &str,
    ) -> Result<(), OperationError> {
        let used = ConnectedRepository::new(layout, url);
        if self.is_connected(layout, url).await? {
            return Ok(());
        }
        self.change(move |stored| {
            stored.connected.insert(0, used);
            stored.connected.truncate(MOST_CONNECTED);
            Ok(())
        })
        .await
    }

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

    /// Editor scelto dall'utente per i file in conflitto, se questa versione di Talea lo conosce.
    pub(crate) async fn editor(&self) -> Result<Option<KnownEditor>, OperationError> {
        self.read(|stored| serde_json::from_value(stored.editor.clone()?).ok())
            .await
    }

    pub(crate) async fn choose_editor(&self, editor: KnownEditor) -> Result<(), OperationError> {
        self.change(move |stored| {
            stored.editor = Some(serde_json::to_value(editor)?);
            Ok(())
        })
        .await
    }

    async fn read<T: Send + 'static>(
        &self,
        select: impl FnOnce(&Stored) -> T + Send + 'static,
    ) -> Result<T, OperationError> {
        let storage = Arc::clone(&self.0);
        let read = tokio::task::spawn_blocking(move || select(&storage.read()));
        read.await
            .map_err(|error| OperationError::new(ErrorCode::Internal, error.to_string()))
    }

    async fn change(
        &self,
        change: impl FnOnce(&mut Stored) -> io::Result<()> + Send + 'static,
    ) -> Result<(), OperationError> {
        let storage = Arc::clone(&self.0);
        let changed = tokio::task::spawn_blocking(move || storage.change(change)).await;
        changed
            .map_err(io::Error::other)
            .flatten()
            .map_err(|error| OperationError::new(ErrorCode::SettingsNotSaved, error.to_string()))
    }
}

impl ConnectedRepository {
    fn new(layout: &RepositoryLayout, url: &str) -> Self {
        Self {
            path: layout.root().to_string_lossy().into_owned(),
            url: url.to_owned(),
        }
    }
}

impl Storage {
    /// Senza preferenze Talea funziona lo stesso: un file illeggibile vale come uno vuoto.
    fn read(&self) -> Stored {
        match self {
            Self::Memory(stored) => stored
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
            Self::Folder(folder) => read_file(&folder.join(FILE)).unwrap_or_else(|error| {
                tracing::warn!(%error, "the settings could not be read");
                Stored::default()
            }),
        }
    }

    fn change(&self, change: impl FnOnce(&mut Stored) -> io::Result<()>) -> io::Result<()> {
        match self {
            Self::Memory(stored) => {
                change(&mut stored.lock().unwrap_or_else(PoisonError::into_inner))
            }
            Self::Folder(folder) => {
                // Il turno finisce quando il file si chiude.
                let turn = File::create(folder.join(LOCK))?;
                turn.lock()?;
                let file = folder.join(FILE);
                let mut stored = match read_file(&file) {
                    Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                        tracing::warn!(%error, "invalid settings were set aside");
                        std::fs::rename(&file, folder.join(INVALID))?;
                        Stored::default()
                    }
                    read => read?,
                };
                change(&mut stored)?;
                let mut temporary = NamedTempFile::new_in(folder)?;
                temporary.write_all(&serde_json::to_vec_pretty(&stored)?)?;
                temporary.persist(&file)?;
                Ok(())
            }
        }
    }
}

/// Il file manca finché non c'è qualcosa da ricordare.
fn read_file(file: &Path) -> io::Result<Stored> {
    match std::fs::read(file) {
        Ok(content) => serde_json::from_slice(&content)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Stored::default()),
        Err(error) => Err(error),
    }
}

fn milliseconds(time: SystemTime) -> Option<i64> {
    let elapsed = time.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(elapsed.as_millis()).ok()
}

#[cfg(test)]
mod tests;
