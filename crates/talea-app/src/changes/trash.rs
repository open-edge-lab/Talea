//! Cestino per ciò che git non conosce: nessun altro lo potrebbe restituire.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use talea_core::{ErrorCode, OperationError, RepositoryLayout, RepositoryPath};
use talea_git::{find_obstructed, remove_empty_folders};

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

/// Un posto libero per la copia di un file che può non esserci più, accanto a dove stava. Se ora una delle sue cartelle
/// è un'altra cosa, per esempio un collegamento che porta fuori dal repository, sta nella cartella principale. `taken`
/// sono i posti già dati ad altre copie, che ancora non si vedono.
pub fn free_place(
    layout: &RepositoryLayout,
    path: &RepositoryPath,
    taken: &BTreeSet<PathBuf>,
) -> PathBuf {
    let root = layout.root();
    let mut file = root.join(path.as_str());
    if find_obstructed(layout, [path]).is_some()
        && let Some(name) = file.file_name()
    {
        file = root.join(name);
    }
    let is_free = |place: &PathBuf| !taken.contains(place) && place.symlink_metadata().is_err();
    let free = places_beside(&file).find(is_free);
    free.unwrap_or(file)
}

/// I posti per una copia accanto a un file: `analysis.replaced.ipynb`, poi `analysis.replaced-2.ipynb`.
fn places_beside(file: &Path) -> impl Iterator<Item = PathBuf> {
    let part = |part: Option<&OsStr>| part.map(|part| part.to_string_lossy().into_owned());
    let name = part(file.file_stem()).unwrap_or_default();
    let extension = part(file.extension()).map_or_else(String::new, |it| format!(".{it}"));
    (1..u32::MAX).map(move |number| {
        let count = if number == 1 {
            String::new()
        } else {
            format!("-{number}")
        };
        file.with_file_name(format!("{name}.replaced{count}{extension}"))
    })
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
    use std::path::Path;

    use talea_core::{RepositoryLayout, RepositoryPath};
    use talea_testkit::{TestRepository, link_folder};

    use super::free_place;

    #[test]
    fn a_copy_never_leaves_the_repository() {
        let test = TestRepository::with_commit();
        let git_dir = test.work_tree().join(".git");
        let layout = RepositoryLayout::WorkTree {
            work_tree: test.work_tree().to_owned(),
            common_dir: git_dir.clone(),
            git_dir,
        };
        let root = layout.root();
        let place = |name: &str| {
            let path = RepositoryPath::parse(name).unwrap();
            let taken = [root.join("twice.replaced.nb")].into();
            let place = free_place(&layout, &path, &taken);
            place.strip_prefix(root).unwrap().to_owned()
        };
        // La cartella può non esserci più.
        let beside = Path::new("notes").join("work.replaced.nb");
        assert_eq!(place("notes/work.nb"), beside);
        std::fs::write(root.join("work.replaced.nb"), "taken").unwrap();
        assert_eq!(place("work.nb"), Path::new("work.replaced-2.nb"));
        // Un'altra copia, che deve ancora nascere, ha già quel posto.
        assert_eq!(place("twice.nb"), Path::new("twice.replaced-2.nb"));
        // O portare altrove: seguendola si scriverebbe fuori.
        let outside = test.parent().join("outside");
        std::fs::create_dir(&outside).unwrap();
        link_folder(&outside, &root.join("notes"));
        assert_eq!(place("notes/other.nb"), Path::new("other.replaced.nb"));
    }
}
