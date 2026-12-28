//! Il clone in corso: uno alla volta. Finché non è finito il suo repository non lo conosce nessuno, e chi lo segue lo indica
//! così.

use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{ErrorCode, OperationError, RepositoryId};

#[derive(Debug, Default)]
pub struct CloneSlot(Mutex<Option<Current>>);

#[derive(Debug, Default)]
struct Current {
    /// Manca finché la cartella non è pronta.
    repository: Option<RepositoryId>,
    /// L'utente può volerlo fermare anche quando non sta scaricando nulla.
    is_unwanted: bool,
}

impl CloneSlot {
    pub fn begin(&self) -> Result<RunningClone<'_>, OperationError> {
        let mut current = self.lock();
        if current.is_some() {
            let detail = "another repository is being cloned";
            return Err(OperationError::new(ErrorCode::RepositoryBusy, detail));
        }
        *current = Some(Current::default());
        Ok(RunningClone(self))
    }

    /// Repository del clone in corso.
    pub fn repository(&self) -> Option<RepositoryId> {
        self.lock().as_ref()?.repository.clone()
    }

    pub fn stop(&self) {
        if let Some(current) = &mut *self.lock() {
            current.is_unwanted = true;
        }
    }

    pub fn stop_if_asked(&self) -> Result<(), OperationError> {
        if self.lock().as_ref().is_some_and(|it| it.is_unwanted) {
            let detail = "the clone was interrupted by the user";
            return Err(OperationError::new(ErrorCode::ChangeInterrupted, detail));
        }
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Option<Current>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Il posto, finché lo si occupa.
#[derive(Debug)]
pub struct RunningClone<'a>(&'a CloneSlot);

impl RunningClone<'_> {
    pub fn is_about(&self, repository: RepositoryId) {
        if let Some(current) = &mut *self.0.lock() {
            current.repository = Some(repository);
        }
    }
}

impl Drop for RunningClone<'_> {
    fn drop(&mut self) {
        *self.0.lock() = None;
    }
}
