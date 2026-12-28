//! Cartelle in cui è permesso aprire un repository.

mod neighbours;
#[cfg(test)]
mod tests;

use std::io;
use std::path::{Component, MAIN_SEPARATOR, Path, PathBuf};

use talea_core::{ErrorCode, OperationError, RepositoryLayout, is_misread_by_git, local_folder_in};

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

    /// Controlla l'indirizzo di un remoto, se è una cartella di questo PC: da lì si leggerebbe, e ci si scriverebbe,
    /// anche se non è fra quelle ammesse. `from` è da dove parte un percorso relativo.
    pub(crate) async fn check_address(
        &self,
        address: &str,
        from: &Path,
    ) -> Result<(), OperationError> {
        if matches!(self, Self::Everywhere) {
            return Ok(());
        }
        let Some(folder) = local_folder_in(address) else {
            // Se c'è un file che si chiama proprio così, git legge quello invece di collegarsi.
            let file = from.join(address);
            let found = tokio::task::spawn_blocking(move || dunce::canonicalize(file)).await;
            return match found {
                Ok(Ok(file)) => self.require(&file),
                _ => Ok(()),
            };
        };
        // Un percorso come `/c/app`: `git` lo passa a un altro programma, che lo legge come `C:/app`.
        let is_converted = cfg!(windows) && folder.starts_with('/') && !folder.starts_with("//");
        if folder.starts_with('~') || is_converted || is_misread_by_git(address) {
            // Git la cercherebbe nella cartella personale, o in un'altra ancora.
            return Err(Self::outside(Path::new(&folder)));
        }
        // Le barre finali git le toglie. La radice del disco non è un repository.
        let folder = folder.trim_end_matches(['/', MAIN_SEPARATOR]);
        if folder.is_empty() {
            return Err(Self::outside(Path::new("/")));
        }
        let (access, folder) = (self.clone(), from.join(folder));
        let checked = tokio::task::spawn_blocking(move || access.check_neighbour(&folder)).await;
        checked.map_err(|error| OperationError::new(ErrorCode::Internal, error.to_string()))?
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
        Err(Self::outside(folder))
    }

    fn outside(folder: &Path) -> OperationError {
        OperationError::new(
            ErrorCode::RepositoryOutsideAllowedRoots,
            format!("{} is outside the allowed folders", folder.display()),
        )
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
