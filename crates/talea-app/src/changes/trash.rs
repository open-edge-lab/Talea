//! Cestino per ciò che git non conosce: nessun altro lo potrebbe restituire.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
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

/// Copia un file accanto a sé, con un nome che nessuno usa.
fn copy_beside(file: &Path) -> io::Result<PathBuf> {
    let mut source = File::open(file)?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        // Uno che può leggere solo il suo autore resta così anche mentre lo si copia, e nel cestino.
        options.mode(source.metadata()?.permissions().mode() & 0o777);
    }
    let mut places = places_beside(file);
    let created = places.find_map(|place| match options.open(&place) {
        Ok(copy) => Some(Ok((place, copy))),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
        Err(error) => Some(Err(error)),
    });
    let taken = || Err(io::ErrorKind::AlreadyExists.into());
    let (place, mut copy) = created.unwrap_or_else(taken)?;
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
    use std::path::Path;

    use talea_core::{RepositoryLayout, RepositoryPath};
    use talea_testkit::{TestRepository, link_folder};

    use super::{TrashCan, free_place};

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

    #[cfg(unix)]
    #[tokio::test]
    async fn a_copy_can_be_read_only_by_whoever_could_read_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let (folder, trash) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let file = folder.path().join("work.nb");
        std::fs::write(&file, "secret").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        let can = TrashCan::Folder(trash.path().to_owned());
        let files = [RepositoryPath::parse("work.nb").unwrap()];
        can.take_copies(folder.path(), &files).await.unwrap();
        let copy = trash.path().join("work.replaced.nb").metadata().unwrap();
        assert_eq!(copy.permissions().mode() & 0o777, 0o600);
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
