//! Cestino per i file che git non conosce: scartati, non li potrebbe restituire nessun altro.

use std::io;
use std::path::{Path, PathBuf};

use talea_core::{ErrorCode, OperationError};
use talea_git::remove_empty_folders;

#[derive(Debug, Clone)]
pub enum TrashCan {
    /// Quello del sistema.
    System,
    /// Una cartella al suo posto, per le prove automatiche.
    Folder(PathBuf),
}

impl TrashCan {
    /// Sposta nel cestino dei file che si trovano sotto `root`, e toglie le cartelle rimaste vuote.
    pub async fn take(&self, root: &Path, files: Vec<PathBuf>) -> Result<(), OperationError> {
        let (can, root) = (self.clone(), root.to_owned());
        // Il cestino può rispondere lentamente, o fare una domanda: fuori dai thread asincroni.
        let moved = tokio::task::spawn_blocking(move || {
            can.move_files(&files)?;
            for file in &files {
                remove_empty_folders(&root, file);
            }
            Ok(())
        });
        moved
            .await
            .map_err(io::Error::other)
            .flatten()
            .map_err(|error| {
                let detail = format!("the files could not be moved to the trash: {error}");
                OperationError::new(ErrorCode::FileNotWritable, detail)
            })
    }

    fn move_files(&self, files: &[PathBuf]) -> io::Result<()> {
        match self {
            Self::System => system().delete_all(files).map_err(io::Error::other),
            Self::Folder(folder) => files.iter().try_for_each(|file| {
                let name = file.file_name().unwrap_or(file.as_os_str());
                std::fs::rename(file, folder.join(name))
            }),
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn system() -> trash::TrashContext {
    trash::TrashContext::default()
}

/// Il modo predefinito passa dal Finder, che chiederebbe il permesso all'utente.
#[cfg(target_os = "macos")]
fn system() -> trash::TrashContext {
    use trash::macos::{DeleteMethod, TrashContextExtMacos};
    let mut context = trash::TrashContext::default();
    context.set_delete_method(DeleteMethod::NsFileManager);
    context
}
