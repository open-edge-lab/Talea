//! Cartelle private di Talea sul PC dell'utente.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use directories::{BaseDirs, ProjectDirs};
use talea_core::product;
use thiserror::Error;

use crate::private_folder;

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
    /// Prepara le cartelle nel posto scelto dall'utente, se c'è, o in quello del sistema.
    pub fn prepare(home: Option<OsString>) -> Result<Self, FoldersError> {
        let data = match home {
            Some(home) => create_reserved(&home)?,
            None => system_data_folder()?,
        };
        let folders = Self { data };
        for folder in [
            folders.settings(),
            folders.logs(),
            folders.certificate(),
            folders.login_codes(),
        ] {
            create(&folder, |folder| std::fs::create_dir_all(folder))?;
        }
        Ok(folders)
    }

    /// Preferenze dell'utente.
    pub fn settings(&self) -> PathBuf {
        self.data.join("settings")
    }

    pub fn logs(&self) -> PathBuf {
        self.data.join("logs")
    }

    /// Immagini delle persone già scaricate. Si può eliminare: tornano da sole.
    pub fn pictures(&self) -> PathBuf {
        self.data.join("pictures")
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

/// Cartella personale dell'utente.
pub fn home_folder() -> Option<PathBuf> {
    BaseDirs::new().map(|folders| folders.home_dir().to_owned())
}

/// Sottocartella riservata, così i permessi del posto scelto dall'utente restano come sono.
fn create_reserved(home: &OsString) -> Result<PathBuf, FoldersError> {
    let folder = PathBuf::from(home).join(product::COMMAND);
    create(&folder, private_folder::create)?;
    Ok(folder)
}

fn system_data_folder() -> Result<PathBuf, FoldersError> {
    let project = ProjectDirs::from("", "", product::NAME).ok_or(FoldersError::NoHome)?;
    let folder = project.data_local_dir().to_owned();
    // Su Windows la cartella dei dati locali è già riservata all'utente.
    #[cfg(unix)]
    create(&folder, private_folder::create)?;
    Ok(folder)
}

fn create(folder: &Path, with: impl FnOnce(&Path) -> io::Result<()>) -> Result<(), FoldersError> {
    with(folder).map_err(|source| FoldersError::Create {
        folder: folder.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::AppFolders;

    #[test]
    fn folders_are_created_inside_the_chosen_home() {
        let home = tempfile::tempdir().unwrap();
        let folders = AppFolders::prepare(Some(home.path().join("talea").into())).unwrap();

        for folder in [folders.settings(), folders.logs(), folders.certificate()] {
            assert!(folder.is_dir());
            assert!(folder.starts_with(home.path()));
        }
    }
}
