//! Il momento in cui si può modificare un repository.

use std::path::Path;
use std::sync::Arc;

use talea_core::{OperationError, RepositoryLayout};
use talea_git::{Arrival, ChangingGit, discover_repository, read_programs};
use tokio::sync::OwnedRwLockWriteGuard;

use super::TrashCan;
use super::kept_in_trash::KeptInTrash;
use crate::open_repositories::OpenRepository;
use crate::settings::Approvals;
use crate::undo::UndoJournal;

/// Turno per modificare un repository: finché esiste, nessun'altra operazione lo legge o lo modifica.
///
/// Averne uno garantisce anche che l'utente si fida dei programmi del repository.
#[derive(Debug)]
pub struct ChangeTurn {
    repository: Arc<OpenRepository>,
    git: ChangingGit,
    trash: TrashCan,
    /// Programmi che l'utente ha approvato.
    approvals: Approvals,
    _turn: OwnedRwLockWriteGuard<()>,
}

impl ChangeTurn {
    pub fn new(
        repository: Arc<OpenRepository>,
        git: ChangingGit,
        trash: TrashCan,
        approvals: Approvals,
        turn: OwnedRwLockWriteGuard<()>,
    ) -> Self {
        Self {
            repository,
            git,
            trash,
            approvals,
            _turn: turn,
        }
    }

    pub fn git(&self) -> &ChangingGit {
        &self.git
    }

    pub fn layout(&self) -> &RepositoryLayout {
        self.repository.layout()
    }

    pub fn journal(&self) -> &UndoJournal {
        self.repository.undo()
    }

    pub fn repository(&self) -> &OpenRepository {
        &self.repository
    }

    pub fn trash(&self) -> &TrashCan {
        &self.trash
    }

    /// Ciò che alla fine va detto all'utente di quello che c'è finito.
    pub fn kept_in_trash(&self) -> KeptInTrash<'_> {
        KeptInTrash::new(&self.git, self.layout())
    }

    /// Vero se l'utente ha approvato tutto ciò che può partire in un'altra cartella dello stesso repository.
    pub async fn trusts_folder(&self, folder: &Path) -> bool {
        let git = self.git.reader().without_filters();
        let Ok(layout) = discover_repository(&git, folder).await else {
            return false;
        };
        let Ok(programs) = read_programs(&git, &layout).await else {
            return false;
        };
        let needed = Approvals::needed_for(&programs.list);
        self.approvals.cover(&needed)
    }

    /// Da chiamare prima di portare dei file nella cartella: gli hook che non ha ancora visto nessuno
    /// partirebbero subito.
    pub async fn beware_of(&self, arrivals: &[Arrival]) -> Result<(), OperationError> {
        Ok(self.git.beware_of(self.layout(), arrivals).await?)
    }

    /// Falso se nel frattempo sono cambiate le impostazioni con cui git legge e scrive i file, e l'utente non
    /// le ha ancora approvate: allora è meglio non toccarne altri.
    pub async fn is_still_trusted(&self) -> bool {
        self.git.is_trusted(self.layout()).await
    }
}
