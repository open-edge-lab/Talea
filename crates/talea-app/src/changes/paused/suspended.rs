//! Un'operazione in pausa, come la si legge dal repository.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ErrorCode, FileChange, Head, OperationError, PausedOperation, RepositoryPath,
    WorkTreeStatus,
};
use talea_git::{Stamps, is_repository, read_proposed_title, read_start, read_status};

use super::own_changes::only_staged;
use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, parse_all};
use crate::changes::moving::ChangeOutcome;

/// Operazione in pausa, e da dove era partita.
pub struct Suspended {
    pub paused: PausedOperation,
    /// Manca se git non lo ricorda.
    pub start: Option<Head>,
    pub status: WorkTreeStatus,
    /// Titolo che git darebbe al commit con cui si conclude, se lo propone lui.
    pub title: Option<String>,
}

impl Suspended {
    /// `expected` è ciò che l'utente vede: se nel frattempo si è passati ad altro, la sua scelta non vale più.
    pub async fn read(
        turn: &ChangeTurn,
        expected: &PausedOperation,
    ) -> Result<Self, OperationError> {
        let status = read_status(turn.git().reader(), turn.layout()).await?;
        let paused = status.paused.clone().ok_or_else(|| {
            let detail = "there is no paused operation";
            OperationError::new(ErrorCode::NothingPaused, detail)
        })?;
        if paused != *expected {
            let detail = format!("the paused operation is now {paused:?}");
            return Err(OperationError::new(ErrorCode::FilesChanged, detail));
        }
        let start = read_start(turn.layout(), &paused, &status.head).await;
        Ok(Self {
            paused,
            start,
            status: without_submodules(turn, status),
            title: read_proposed_title(turn.layout()).await?,
        })
    }

    /// Quando sono stati scritti i file dell'operazione, in conflitto o in stage.
    pub fn stamps(&self, turn: &ChangeTurn) -> Result<Stamps, OperationError> {
        let of_operation = only_staged(&self.status);
        let files = parse_all(ChangedFiles::of(&of_operation).tracked)?;
        Ok(Stamps::of(turn.layout(), &files))
    }

    /// Modifiche che impediscono a un rebase di andare avanti. Git si rifiuta senza dire quali sono, o
    /// saltando un commit le butta via.
    pub fn in_the_way(&self) -> Option<ChangeOutcome> {
        in_the_way(&self.paused, &self.status)
    }
}

/// Come [`Suspended::in_the_way`], per uno stato letto dopo.
pub fn in_the_way(paused: &PausedOperation, status: &WorkTreeStatus) -> Option<ChangeOutcome> {
    let PausedOperation::Rebase { commit, .. } = paused else {
        return None;
    };
    // Fra un commit e l'altro ciò che è in stage non appartiene a nessuno dei due: ne serve uno suo.
    let staged = status.staged.iter().filter(|_| commit.is_none());
    let files = status.unstaged.iter().chain(staged);
    let files: BTreeSet<_> = files.map(|file| file.path.clone()).collect();
    let files = files.into_iter().collect::<Vec<_>>();
    (!files.is_empty()).then_some(ChangeOutcome::Blocked { files })
}

/// Un submodule resta sul commit dov'era, e allora sembra modificato. Git va avanti lo stesso. Un repository al posto
/// di un file invece lo cancellerebbe.
pub fn without_submodules(turn: &ChangeTurn, mut status: WorkTreeStatus) -> WorkTreeStatus {
    let root = turn.layout().root();
    let is_file = |file: &FileChange| {
        let path = RepositoryPath::parse(file.path.as_str());
        file.change != ChangeKind::Modified || path.is_none_or(|path| !is_repository(root, &path))
    };
    status.unstaged.retain(is_file);
    status
}
