//! Un file in conflitto che torna com'era prima di una scelta.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, ErrorCode, OperationError, RepositoryPath};
use talea_git::{
    ChangedConflict, ConflictChange, ConflictState, GitError, Halfway, LeftFile, StagedFile,
    Stamps, is_missing,
};

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope};
use super::unregistered::keep_what_is_not_back;
use super::work_return::WorkReturn;

/// Come annullare una scelta su un conflitto.
#[derive(Debug, Clone)]
pub struct ConflictReturn {
    /// Manca se la scelta non ha toccato il file: allora non lo tocca nemmeno chi la annulla.
    work: Option<WorkReturn>,
    before: StagedFile,
    /// Ciò che ha lasciato la scelta.
    after: ConflictState,
}

impl ConflictReturn {
    pub fn path(&self) -> &RepositoryPath {
        self.before.path()
    }

    /// Vero se il file e lo stage sono ancora come li ha lasciati la scelta, o se lo stage è già tornato quello di
    /// prima.
    pub async fn is_possible(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        let now = self.staged_now(turn).await?;
        let is_known = now == self.before || now == *self.after.staged();
        Ok(is_known
            && match &self.work {
                // Dove il file non c'è più non c'è nulla da perdere.
                Some(work) => {
                    is_missing(turn.layout(), self.path()) || work.is_possible(turn).await?
                }
                None => true,
            })
    }

    pub async fn apply(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let copy = LocalWork::keep(turn, files_of(self.path()), Scope::Files).await?;
        // Dopo averlo copiato: ciò che si salva da qui in poi si nota.
        if !self.is_possible(turn).await? {
            let detail = "the file was changed in the meantime";
            return Err(OperationError::new(ErrorCode::UndoBlocked, detail));
        }
        let file = match &self.work {
            Some(work) if !work.already_back(turn).await?.contains(self.path()) => {
                Some(work.earlier().new_file(turn, self.path()).await?)
            }
            _ => None,
        };
        let now = self.after.with(self.staged_now(turn).await?);
        let change = ConflictChange::going_back(now.clone(), self.before.clone(), file);
        change_conflict(turn, now, change, &copy).await?;
        Ok(())
    }

    async fn staged_now(&self, turn: &ChangeTurn) -> Result<StagedFile, GitError> {
        StagedFile::read(turn.git().reader(), turn.layout(), self.path()).await
    }
}

/// Esegue un cambiamento, e dice come annullarlo e quando è stato scritto il file nuovo. `copy` è il file di prima. Se qualcosa non riesce torna tutto
/// com'era, tranne ciò che nel frattempo ha cambiato qualcun altro.
pub async fn change_reversibly(
    turn: &ChangeTurn,
    state: ConflictState,
    change: ConflictChange,
    copy: LocalWork,
) -> Result<(ConflictReturn, Option<Stamps>), OperationError> {
    let before = state.staged().clone();
    let changed = change_conflict(turn, state, change, &copy).await?;
    let ChangedConflict { state, written } = changed;
    let work = match &written {
        Some(written) => match WorkReturn::prepare(turn, copy.clone(), None).await {
            Ok(work) => Some(work.without_saved_since(turn, written)),
            Err(error) => {
                // Senza sapere come annullarlo, è come se non fosse riuscito.
                go_back(turn, state, before, written, &copy).await;
                return Err(keep_if_lost(turn, &copy, error).await);
            }
        },
        None => None,
    };
    let back = ConflictReturn {
        work,
        before,
        after: state,
    };
    Ok((back, written))
}

async fn change_conflict(
    turn: &ChangeTurn,
    state: ConflictState,
    change: ConflictChange,
    copy: &LocalWork,
) -> Result<ChangedConflict, OperationError> {
    let changed = change.apply(turn.git(), turn.layout(), copy.stamps());
    match Box::pin(changed).await {
        Ok(changed) => Ok(changed),
        Err(Halfway {
            error,
            was_shown,
            left,
        }) => {
            if let Some(left) = &left {
                take_file_back(turn, state, left, copy).await;
            }
            let stopped = error.into();
            if was_shown {
                Err(keep_if_lost(turn, copy, stopped).await)
            } else {
                Err(stopped)
            }
        }
    }
}

/// Il file di prima può contenere ciò che l'utente ha scritto, e che non è in nessun altro posto. Se non è potuto
/// tornare, per esempio perché un hook ha già registrato quello nuovo, va nel cestino. Restituisce l'errore da dare
/// all'utente: `stopped`, o dove lo trova.
async fn keep_if_lost(
    turn: &ChangeTurn,
    copy: &LocalWork,
    stopped: OperationError,
) -> OperationError {
    let back = copy.unchanged(turn).await.unwrap_or_default();
    if copy.files().iter().all(|path| back.contains(path)) {
        return stopped;
    }
    keep_what_is_not_back(turn, copy, |_| true, &BTreeSet::new(), stopped).await
}

/// Rimette il file di prima, dopo un cambiamento che lo ha sostituito ma non è arrivato allo stage.
async fn take_file_back(
    turn: &ChangeTurn,
    state: ConflictState,
    left: &LeftFile,
    copy: &LocalWork,
) {
    let (path, before) = (state.path().clone(), state.staged().clone());
    if go_back(turn, state, before.clone(), &left.written, copy).await {
        return;
    }
    // Qualcun altro usa lo stage, o è andato avanti. Se ci ha messo il file nuovo va bene quello: se no nella cartella
    // sembrerebbe una modifica che nessuno ha chiesto.
    let taking = async {
        let now = StagedFile::read(turn.git().reader(), turn.layout(), &path).await?;
        if now == before || now != left.wanted {
            copy.put_back(turn, &left.written).await?;
        }
        Ok::<_, OperationError>(())
    };
    if let Err(error) = taking.await {
        tracing::error!(%error, "a file in conflict could not go back to how it was");
    }
}

/// Rimette il file di prima, e `before` nello stage, se da `state` nessun altro è andato avanti e se il file è ancora
/// quello che ha scritto Talea: `written` è quando. Vero se ci è riuscita.
async fn go_back(
    turn: &ChangeTurn,
    state: ConflictState,
    before: StagedFile,
    written: &Stamps,
    copy: &LocalWork,
) -> bool {
    let going_back = async {
        let file = copy.new_file(turn, state.path()).await?;
        let change = ConflictChange::going_back(state, before, Some(file));
        let changed = change.apply(turn.git(), turn.layout(), written);
        Box::pin(changed)
            .await
            .map_err(|halfway: Halfway| halfway.error)
    };
    match going_back.await {
        Ok(_) => true,
        Err(error) => {
            // All'utente interessa perché non è riuscito il cambiamento.
            tracing::warn!(%error, "a conflict could not go back to how it was");
            false
        }
    }
}

pub fn files_of(path: &RepositoryPath) -> ChosenFiles {
    ChosenFiles::from(path.clone())
}
