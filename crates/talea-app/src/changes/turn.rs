//! Il momento in cui si può modificare un repository.

use std::sync::Arc;

use talea_core::{OperationError, RepositoryId, RepositoryLayout};
use talea_git::ChangingGit;
use tokio::sync::OwnedRwLockWriteGuard;

use super::TrashCan;
use crate::open_repositories::OpenRepository;
use crate::state::AppState;
use crate::undo::UndoJournal;

/// Turno per modificare un repository: finché esiste, nessun'altra operazione lo legge o lo modifica.
///
/// Averne uno garantisce anche che l'utente si fida dei programmi del repository.
#[derive(Debug)]
pub struct ChangeTurn {
    repository: Arc<OpenRepository>,
    git: ChangingGit,
    trash: TrashCan,
    _turn: OwnedRwLockWriteGuard<()>,
}

impl ChangeTurn {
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
}

impl AppState {
    /// Aspetta il proprio turno per modificare un repository aperto.
    pub(crate) async fn change(&self, id: &RepositoryId) -> Result<ChangeTurn, OperationError> {
        let repository = self.repository(id).await?;
        let git = self.changing_git(&repository).await?;
        let turn = repository.queue().change_turn().await;
        Ok(ChangeTurn {
            repository,
            git,
            trash: self.trash().clone(),
            _turn: turn,
        })
    }
}
