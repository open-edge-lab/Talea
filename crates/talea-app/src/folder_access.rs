//! Cartelle in cui è permesso aprire un repository.

use std::io;
use std::path::{Component, Path, PathBuf};

use talea_core::{ErrorCode, OperationError, RepositoryLayout, local_folder_in};

/// Limite scelto da chi avvia Talea.
#[derive(Debug, Clone)]
pub enum FolderAccess {
    /// Finestra desktop: l'utente sceglie le cartelle con il selettore del sistema.
    Everywhere,
    /// Servizio web: solo dentro queste cartelle, già nella forma restituita dal sistema.
    Within(Vec<PathBuf>),
}

impl FolderAccess {
    /// Limita l'accesso alle cartelle indicate, che devono esistere.
    pub async fn within(roots: Vec<PathBuf>) -> Result<Self, OperationError> {
        let mut resolved = Vec::with_capacity(roots.len());
        for root in roots {
            resolved.push(canonicalize(root).await?);
        }
        Ok(Self::Within(resolved))
    }

    /// Riporta la cartella alla sua forma reale, senza collegamenti, e controlla che sia ammessa.
    pub(crate) async fn resolve(&self, folder: PathBuf) -> Result<PathBuf, OperationError> {
        if !folder.is_absolute() {
            return Err(path_not_found(&folder, "the path is not absolute"));
        }
        // Prima di toccare il disco: un percorso di rete come `\\server\x` farebbe già partire
        // una connessione.
        self.require(&folder)?;
        let folder = canonicalize(folder).await?;
        self.require(&folder)?;
        Ok(folder)
    }

    /// Percorso di una cartella ancora da creare, dentro una che esiste ed è ammessa.
    pub(crate) async fn resolve_new(&self, folder: PathBuf) -> Result<PathBuf, OperationError> {
        let (Some(parent), Some(Component::Normal(name))) =
            (folder.parent(), folder.components().next_back())
        else {
            return Err(path_not_found(&folder, "it is not the name of a folder"));
        };
        let folder = self.resolve(parent.to_owned()).await?.join(name);
        // Se c'è già può essere un collegamento, che porta fuori dalle cartelle ammesse.
        let is_link = folder
            .symlink_metadata()
            .is_ok_and(|found| found.is_symlink());
        if is_link {
            self.resolve(folder).await
        } else {
            Ok(folder)
        }
    }

    /// Controlla che una cartella da eliminare sia ammessa. Può essere già stata cancellata a mano: allora
    /// conta solo il suo percorso.
    pub(crate) async fn check_removal(&self, folder: &Path) -> Result<(), OperationError> {
        self.require(folder)?;
        let found = folder.symlink_metadata();
        if found.is_err_and(|error| error.kind() == io::ErrorKind::NotFound) {
            return Ok(());
        }
        self.resolve(folder.to_owned()).await.map(drop)
    }

    /// Controlla l'indirizzo di un remoto, se è una cartella di questo PC: da lì si leggerebbe, e ci si scriverebbe, anche
    /// se non è fra quelle ammesse. `from` è da dove parte un percorso relativo.
    pub(crate) async fn check_address(
        &self,
        address: &str,
        from: &Path,
    ) -> Result<(), OperationError> {
        let Some(folder) = local_folder_in(address) else {
            return Ok(());
        };
        if matches!(self, Self::Everywhere) {
            return Ok(());
        }
        let folder = PathBuf::from(folder);
        if folder.has_root() {
            return self.resolve(folder).await.map(drop);
        }
        self.require(&canonicalize(from.join(folder)).await?)
    }

    /// Come [`Self::resolve`], per tutte le cartelle di un repository.
    pub(crate) async fn resolve_layout(
        &self,
        layout: RepositoryLayout,
    ) -> Result<RepositoryLayout, OperationError> {
        Ok(match layout {
            RepositoryLayout::Bare { git_dir } => RepositoryLayout::Bare {
                git_dir: self.resolve(git_dir).await?,
            },
            RepositoryLayout::WorkTree {
                work_tree,
                git_dir,
                common_dir,
            } => RepositoryLayout::WorkTree {
                work_tree: self.resolve(work_tree).await?,
                git_dir: self.resolve(git_dir).await?,
                common_dir: self.resolve(common_dir).await?,
            },
        })
    }

    /// Dice se il percorso è fra quelli ammessi, senza guardare che cosa c'è sul disco.
    pub(crate) fn allows(&self, folder: &Path) -> bool {
        match self {
            Self::Everywhere => true,
            Self::Within(roots) => roots.iter().any(|root| is_within(folder, root)),
        }
    }

    fn require(&self, folder: &Path) -> Result<(), OperationError> {
        if self.allows(folder) {
            return Ok(());
        }
        Err(OperationError::new(
            ErrorCode::RepositoryOutsideAllowedRoots,
            format!("{} is outside the allowed folders", folder.display()),
        ))
    }
}

async fn canonicalize(folder: PathBuf) -> Result<PathBuf, OperationError> {
    let requested = folder.clone();
    // Una cartella di rete irraggiungibile può bloccare a lungo: fuori dai thread asincroni.
    let resolved = tokio::task::spawn_blocking(move || dunce::canonicalize(folder)).await;
    match resolved {
        Ok(Ok(folder)) if folder.is_dir() => Ok(folder),
        Ok(Ok(file)) => Err(path_not_found(&file, "it is not a folder")),
        Ok(Err(error)) => Err(path_not_found(&requested, &error.to_string())),
        Err(error) => Err(OperationError::new(ErrorCode::Internal, error.to_string())),
    }
}

fn path_not_found(folder: &Path, reason: &str) -> OperationError {
    OperationError::new(
        ErrorCode::PathNotFound,
        format!("{}: {reason}", folder.display()),
    )
}

/// Confronta i percorsi pezzo per pezzo, senza maiuscole e minuscole dove il sistema le ignora.
fn is_within(folder: &Path, root: &Path) -> bool {
    let mut folder = folder.components();
    let no_way_up = folder
        .clone()
        .all(|component| component != Component::ParentDir);
    no_way_up
        && root
            .components()
            .all(|expected| folder.next().is_some_and(|c| is_same(c, expected)))
}

fn is_same(first: Component<'_>, second: Component<'_>) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        let lowercase =
            |component: Component<'_>| component.as_os_str().to_string_lossy().to_lowercase();
        lowercase(first) == lowercase(second)
    } else {
        first == second
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use talea_core::ErrorCode;

    use super::{FolderAccess, is_within};

    #[test]
    fn only_the_root_and_its_content_are_inside() {
        let root = Path::new("/home/me/projects");
        for inside in ["/home/me/projects", "/home/me/projects/talea/src"] {
            assert!(is_within(Path::new(inside), root), "{inside}");
        }
        for outside in [
            "/home/me",
            "/home/me/projects-old",
            "/home/me/projects/../secret",
            "/etc",
        ] {
            assert!(!is_within(Path::new(outside), root), "{outside}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn letter_case_does_not_matter_on_windows() {
        assert!(is_within(
            Path::new(r"d:\PROJECTS\talea"),
            Path::new(r"D:\Projects")
        ));
        assert!(!is_within(
            Path::new(r"\\server\share\talea"),
            Path::new(r"D:\Projects")
        ));
    }

    #[tokio::test]
    async fn folder_outside_the_roots_is_refused_before_looking_for_it() {
        let allowed = tempfile::tempdir().unwrap();
        let access = FolderAccess::within(vec![allowed.path().to_owned()])
            .await
            .unwrap();
        let outside = allowed.path().parent().unwrap().join("does-not-exist");

        let error = access.resolve(outside).await.unwrap_err();

        assert_eq!(error.code, ErrorCode::RepositoryOutsideAllowedRoots);
    }

    #[tokio::test]
    async fn missing_root_is_an_error() {
        let missing = tempfile::tempdir().unwrap().path().join("missing");
        let error = FolderAccess::within(vec![missing]).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::PathNotFound);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn link_that_leaves_the_roots_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let allowed = folder.path().join("allowed");
        let secret = folder.path().join("secret");
        std::fs::create_dir(&allowed).unwrap();
        std::fs::create_dir(&secret).unwrap();
        std::os::unix::fs::symlink(&secret, allowed.join("link")).unwrap();
        let access = FolderAccess::within(vec![allowed.clone()]).await.unwrap();

        let error = access.resolve(allowed.join("link")).await.unwrap_err();

        assert_eq!(error.code, ErrorCode::RepositoryOutsideAllowedRoots);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn new_folder_that_is_already_a_link_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let allowed = folder.path().join("allowed");
        std::fs::create_dir(&allowed).unwrap();
        std::os::unix::fs::symlink(folder.path(), allowed.join("link")).unwrap();
        let access = FolderAccess::within(vec![allowed.clone()]).await.unwrap();
        let error = access.resolve_new(allowed.join("link")).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::RepositoryOutsideAllowedRoots);
        assert!(access.resolve_new(allowed.join("new")).await.is_ok());
    }

    #[tokio::test]
    async fn relative_paths_are_refused() {
        let error = FolderAccess::Everywhere
            .resolve(PathBuf::from("talea"))
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::PathNotFound);
    }
}
