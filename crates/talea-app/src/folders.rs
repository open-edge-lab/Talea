//! Cartelle private di Talea sul PC dell'utente.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use talea_core::product;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FoldersError {
    #[error("the user has no home folder")]
    NoHome,
    #[error("{} could not be created", folder.display())]
    Create { folder: PathBuf, source: io::Error },
}

/// Cartelle dei dati, leggibili solo dall'utente.
#[derive(Debug, Clone)]
pub struct AppFolders {
    data: PathBuf,
}

impl AppFolders {
    /// Usa la cartella indicata, se c'è, altrimenti quella prevista dal sistema operativo.
    pub fn prepare(home: Option<OsString>) -> Result<Self, FoldersError> {
        let data = match home {
            Some(home) => PathBuf::from(home),
            None => ProjectDirs::from("", "", product::NAME)
                .ok_or(FoldersError::NoHome)?
                .data_local_dir()
                .to_owned(),
        };
        let folders = Self { data };
        for folder in [folders.logs(), folders.certificate(), folders.login_codes()] {
            create_private(&folder).map_err(|source| FoldersError::Create { folder, source })?;
        }
        Ok(folders)
    }

    pub fn logs(&self) -> PathBuf {
        self.data.join("logs")
    }

    /// Certificato e chiave del servizio web.
    pub fn certificate(&self) -> PathBuf {
        self.data.join("certificate")
    }

    /// Impronte dei codici di accesso non ancora usati.
    pub fn login_codes(&self) -> PathBuf {
        self.data.join("login-codes")
    }
}

/// Su Windows la cartella dei dati locali è già riservata all'utente dal sistema.
#[cfg(windows)]
fn create_private(folder: &Path) -> io::Result<()> {
    std::fs::create_dir_all(folder)
}

#[cfg(unix)]
fn create_private(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    // `mode` vale solo per le cartelle appena create: qui si correggono quelle già esistenti.
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
}

#[cfg(test)]
mod tests {
    use super::AppFolders;

    #[test]
    fn folders_are_created_inside_the_chosen_home() {
        let home = tempfile::tempdir().unwrap();
        let folders = AppFolders::prepare(Some(home.path().join("talea").into())).unwrap();

        for folder in [folders.logs(), folders.certificate(), folders.login_codes()] {
            assert!(folder.is_dir());
            assert!(folder.starts_with(home.path()));
        }
    }
}
