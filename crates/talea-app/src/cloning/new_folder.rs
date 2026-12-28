//! La cartella in cui nasce un repository.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use talea_core::{ErrorCode, OperationError};

/// Su Windows un antivirus può tenere occupato per un attimo un file appena scritto.
const TRIES: u32 = 5;
const PAUSE: Duration = Duration::from_millis(200);

#[derive(Debug)]
pub struct NewFolder {
    path: PathBuf,
    /// Falso se c'era già, vuota.
    is_ours: bool,
}

impl NewFolder {
    /// Può esserci già, se è vuota.
    pub fn prepare(path: PathBuf) -> Result<Self, OperationError> {
        let is_ours = match std::fs::create_dir(&path) {
            Ok(()) => true,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                if !is_empty_folder(&path) {
                    let detail = format!("{} is not empty", path.display());
                    return Err(OperationError::new(ErrorCode::FolderNotEmpty, detail));
                }
                false
            }
            Err(error) => return Err(not_writable(&path, &error)),
        };
        Ok(Self { path, is_ours })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn git_dir(&self) -> PathBuf {
        self.path.join(".git")
    }

    /// Toglie i dati di git, scritti finora solo da Talea.
    pub async fn clear(&self) -> Result<(), OperationError> {
        let place = self.git_dir();
        let mut tries = 0;
        loop {
            let removed = std::fs::remove_dir_all(&place);
            match removed {
                Ok(()) => return Ok(()),
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
                Err(error) if tries == TRIES => return Err(not_writable(&place, &error)),
                Err(_) => tries += 1,
            }
            tokio::time::sleep(PAUSE).await;
        }
    }

    /// Toglie ciò che un clone non riuscito ha lasciato. Se intanto nella cartella qualcuno ha messo altro, quello
    /// resta.
    pub async fn remove(self) {
        if let Err(error) = self.clear().await {
            tracing::warn!(%error, "a failed clone left something behind");
        }
        if self.is_ours
            && let Err(error) = std::fs::remove_dir(&self.path)
        {
            tracing::warn!(%error, folder = %self.path.display(), "the folder of a failed clone is still there");
        }
    }
}

fn is_empty_folder(path: &Path) -> bool {
    path.read_dir()
        .is_ok_and(|mut entries| entries.next().is_none())
}

fn not_writable(path: &Path, error: &io::Error) -> OperationError {
    let detail = format!("{}: {error}", path.display());
    OperationError::new(ErrorCode::FileNotWritable, detail)
}

#[cfg(test)]
mod tests {
    use talea_core::ErrorCode;

    use super::NewFolder;

    #[tokio::test]
    async fn only_what_the_clone_wrote_goes_away() {
        let parent = tempfile::tempdir().unwrap();
        let place = parent.path().join("new");
        let write_data = |folder: &NewFolder| {
            std::fs::create_dir(folder.git_dir()).unwrap();
            std::fs::write(folder.git_dir().join("config"), "").unwrap();
        };
        let folder = NewFolder::prepare(place.clone()).unwrap();
        write_data(&folder);
        folder.remove().await;
        assert!(!place.exists());

        // C'era già.
        std::fs::create_dir(&place).unwrap();
        let folder = NewFolder::prepare(place.clone()).unwrap();
        write_data(&folder);
        folder.remove().await;
        assert!(place.exists() && !place.join(".git").exists());

        std::fs::remove_dir(&place).unwrap();
        let folder = NewFolder::prepare(place.clone()).unwrap();
        write_data(&folder);
        std::fs::write(place.join("notes.txt"), "mine").unwrap();
        folder.remove().await;
        let notes = std::fs::read_to_string(place.join("notes.txt"));
        assert_eq!(notes.unwrap(), "mine");
        assert!(!place.join(".git").exists());

        let taken = NewFolder::prepare(place).unwrap_err();
        assert_eq!(taken.code, ErrorCode::FolderNotEmpty);
        let nowhere = NewFolder::prepare(parent.path().join("missing/new")).unwrap_err();
        assert_eq!(nowhere.code, ErrorCode::FileNotWritable);
    }
}
