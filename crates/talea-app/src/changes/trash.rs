//! Cestino per ciò che git non conosce: nessun altro lo potrebbe restituire.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use talea_core::{ErrorCode, OperationError, RepositoryPath};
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
        let root = root.to_owned();
        self.work(move |can| {
            can.move_files(&files)?;
            for file in &files {
                remove_empty_folders(&root, file);
            }
            Ok(())
        })
        .await
    }

    /// Mette nel cestino una copia di alcuni file, che restano dove sono. La copia ha un nome suo: ripristinandola non
    /// prende il posto di nessuno.
    pub async fn take_copies(
        &self,
        root: &Path,
        files: &[RepositoryPath],
    ) -> Result<(), OperationError> {
        let files: Vec<_> = files.iter().map(|path| root.join(path.as_str())).collect();
        self.work(move |can| {
            let mut copies = Vec::new();
            let made = files.iter().try_for_each(|file| {
                copies.push(copy_beside(file)?);
                Ok(())
            });
            let taken = made.and_then(|()| can.move_files(&copies));
            if taken.is_err() {
                for copy in copies {
                    // Una che non si riesce a togliere resta accanto all'originale, dove l'utente la vede.
                    let _ = std::fs::remove_file(copy);
                }
            }
            taken
        })
        .await
    }

    /// Il cestino può rispondere lentamente, o fare una domanda: fuori dai thread asincroni.
    async fn work(
        &self,
        work: impl FnOnce(&Self) -> io::Result<()> + Send + 'static,
    ) -> Result<(), OperationError> {
        let can = self.clone();
        let done = tokio::task::spawn_blocking(move || work(&can)).await;
        done.map_err(io::Error::other).flatten().map_err(|error| {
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

/// Copia un file accanto a sé, con un nome che nessuno usa: `analysis.replaced.ipynb`.
fn copy_beside(file: &Path) -> io::Result<PathBuf> {
    let part = |part: Option<&OsStr>| part.map(|part| part.to_string_lossy().into_owned());
    let name = part(file.file_stem()).unwrap_or_default();
    let extension = part(file.extension()).map_or_else(String::new, |it| format!(".{it}"));
    let mut source = File::open(file)?;
    let mut number = 1;
    let (place, mut copy) = loop {
        let count = if number == 1 {
            String::new()
        } else {
            format!("-{number}")
        };
        let place = file.with_file_name(format!("{name}.replaced{count}{extension}"));
        match File::create_new(&place) {
            Ok(copy) => break (place, copy),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    };
    if let Err(error) = io::copy(&mut source, &mut copy) {
        drop(copy);
        let _ = std::fs::remove_file(&place);
        return Err(error);
    }
    Ok(place)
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

#[cfg(test)]
mod tests {
    use talea_core::RepositoryPath;

    use super::TrashCan;

    #[tokio::test]
    async fn a_copy_goes_to_the_trash_and_the_file_stays() {
        let (folder, trash) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let can = TrashCan::Folder(trash.path().to_owned());
        let write = |name: &str| std::fs::write(folder.path().join(name), name).unwrap();
        write("work.nb");
        write("plain");
        // Qualcuno ha già ripristinato una copia precedente.
        write("work.replaced.nb");
        let files = ["work.nb", "plain"].map(|name| RepositoryPath::parse(name).unwrap());
        can.take_copies(folder.path(), &files).await.unwrap();
        let names = |place: &tempfile::TempDir| {
            let entries = std::fs::read_dir(place.path()).unwrap();
            let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<_> = names.collect();
            names.sort();
            names
        };
        assert_eq!(names(&trash), ["plain.replaced", "work.replaced-2.nb"]);
        assert_eq!(names(&folder), ["plain", "work.nb", "work.replaced.nb"]);
        let copy = std::fs::read_to_string(trash.path().join("work.replaced-2.nb"));
        assert_eq!(copy.unwrap(), "work.nb");
    }

    /// Senza un cestino non si sostituisce nulla, e non resta niente a metà.
    #[tokio::test]
    async fn nothing_is_left_behind_without_a_trash() {
        let folder = tempfile::tempdir().unwrap();
        let can = TrashCan::Folder(folder.path().join("missing"));
        std::fs::write(folder.path().join("work.nb"), "work").unwrap();
        let files = [RepositoryPath::parse("work.nb").unwrap()];
        can.take_copies(folder.path(), &files).await.unwrap_err();
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}
