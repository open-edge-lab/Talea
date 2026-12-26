//! Il momento in cui si può modificare un repository.

use std::path::Path;
use std::sync::Arc;

use talea_core::{OperationError, RepositoryLayout};
use talea_git::{Arrival, ChangingGit, RepositoryPrograms, discover_repository, read_programs};
use tokio::sync::OwnedRwLockWriteGuard;

use super::TrashCan;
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
    trust: TurnTrust,
    _turn: OwnedRwLockWriteGuard<()>,
}

/// Programmi del repository all'inizio del turno, e quelli che l'utente ha approvato.
#[derive(Debug)]
pub struct TurnTrust {
    pub approvals: Approvals,
    pub programs: RepositoryPrograms,
}

impl ChangeTurn {
    pub fn new(
        repository: Arc<OpenRepository>,
        git: ChangingGit,
        trash: TrashCan,
        trust: TurnTrust,
        turn: OwnedRwLockWriteGuard<()>,
    ) -> Self {
        Self {
            repository,
            git,
            trash,
            trust,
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
        self.trust.approvals.cover(&needed)
    }

    /// Da chiamare prima di passare a un altro commit. Se cambia gli hook, che stanno fra i file di lavoro,
    /// quelli nuovi partirebbero subito, senza che nessuno li abbia visti: allora non ne parte nessuno.
    pub async fn beware_of_hooks(&self, arrivals: &[Arrival]) -> Result<(), OperationError> {
        let hooks = &self.trust.programs.hooks;
        let git = self.git.reader();
        if hooks.is_changed_by(git, self.layout(), arrivals).await? {
            tracing::info!("the hooks would change: none runs until the user has seen them");
            self.git.silence_hooks();
        }
        Ok(())
    }

    /// Da chiamare dopo essere passati a un altro commit, che può aver portato altri programmi. Quelli che
    /// l'utente non ha visto non partono più. Falso se fra loro ce n'è di quelli con cui git legge e scrive
    /// i file: allora è meglio non toccarne altri.
    ///
    /// Non può fallire, perché il commit è già cambiato: se non si riesce a sapere che cosa può partire, non
    /// parte più nulla.
    pub async fn is_still_trusted(&self) -> bool {
        if !self.trust.programs.can_change() {
            return true;
        }
        let current = match read_programs(self.git.reader(), self.layout()).await {
            Ok(current) => current,
            Err(error) => {
                tracing::warn!(%error, "the programs of the repository are unknown: none runs");
                self.git.silence_hooks();
                self.git.silence_filters();
                return false;
            }
        };
        let needed = Approvals::needed_for(&current.list);
        let is_covered = |is_hook| self.trust.approvals.cover(&needed.of_hooks(is_hook));
        if !is_covered(true) {
            self.git.silence_hooks();
        }
        let is_trusted = is_covered(false);
        if !is_trusted {
            self.git.silence_filters();
        }
        is_trusted
    }
}
