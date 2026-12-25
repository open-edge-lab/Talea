//! Storia di un repository aperto.
//!
//! La prima volta si legge tutta e le righe compaiono mentre arrivano. Poi si leggono solo i
//! commit nuovi: quelli già in memoria non cambiano mai.

mod answers;
mod loaded;
mod query;
mod rows;
mod view;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_core::{ErrorCode, OperationError, References, RepositoryLayout, Risk};
use talea_git::{Git, read_history, read_references};
use tokio::sync::watch;
use tokio_util::task::AbortOnDropHandle;

pub(crate) use self::loaded::Loaded;
pub use self::query::HistoryQuery;
pub use self::rows::{HistoryRow, HistoryRows, RowKind};
pub use self::view::HistoryView;
use crate::repo_queue::RepositoryQueue;

#[derive(Debug, Default)]
pub struct History {
    loaded: Mutex<Loaded>,
    /// Cambia a ogni gruppo di commit letti, per svegliare chi li aspetta.
    progress: watch::Sender<()>,
    reading: Mutex<Option<AbortOnDropHandle<()>>>,
}

/// Dove e con cosa leggere la storia.
#[derive(Debug, Clone)]
pub struct HistorySource {
    pub git: Git,
    pub layout: RepositoryLayout,
    pub queue: RepositoryQueue,
}

impl History {
    /// Rilegge i riferimenti e, se portano a commit nuovi, ne avvia la lettura senza aspettarla.
    pub async fn refresh(
        self: &Arc<Self>,
        source: HistorySource,
    ) -> Result<Arc<References>, OperationError> {
        let read = read_references(&source.git, &source.layout);
        let references = Arc::new(source.queue.run(Risk::Read, read).await?);
        let missing = lock(&self.loaded).follow(Arc::clone(&references));
        if let Some(missing) = missing {
            let history = Arc::clone(self);
            let task = tokio::spawn(async move { history.read(source, missing).await });
            // La lettura precedente, se c'è ancora, si interrompe: serviva a riferimenti superati.
            *lock(&self.reading) = Some(AbortOnDropHandle::new(task));
        }
        self.progress.send_replace(());
        Ok(references)
    }

    async fn read(&self, source: HistorySource, missing: loaded::Missing) {
        let receive = |commits| {
            lock(&self.loaded).receive(commits);
            self.progress.send_replace(());
        };
        let read = read_history(
            &source.git,
            &source.layout,
            &missing.tips,
            &missing.known,
            receive,
        );
        let outcome = source.queue.run(Risk::Read, read).await;
        lock(&self.loaded).finish(outcome.map_err(OperationError::from));
        self.progress.send_replace(());
    }

    pub fn is_started(&self) -> bool {
        lock(&self.loaded).is_started()
    }

    /// Risponde appena la storia letta finora basta, cioè quando `answer` restituisce qualcosa.
    ///
    /// I calcoli su una storia lunga impegnano il processore: girano fuori dai thread che servono
    /// le altre richieste.
    pub(crate) async fn answer<T: Send + 'static>(
        self: &Arc<Self>,
        answer: impl Fn(&mut Loaded) -> Option<T> + Clone + Send + 'static,
    ) -> Result<T, OperationError> {
        let mut progress = self.progress.subscribe();
        loop {
            progress.mark_unchanged();
            let history = Arc::clone(self);
            let attempt = answer.clone();
            let answered = tokio::task::spawn_blocking(move || {
                let mut loaded = lock(&history.loaded);
                loaded.check()?;
                Ok(attempt(&mut loaded))
            });
            let answered: Result<Option<T>, OperationError> =
                answered.await.unwrap_or_else(|error| Err(stopped(&error)));
            if let Some(answer) = answered? {
                return Ok(answer);
            }
            progress.changed().await.map_err(|error| stopped(&error))?;
        }
    }
}

fn stopped(error: &dyn std::error::Error) -> OperationError {
    OperationError::new(
        ErrorCode::Internal,
        format!("the history was closed: {error}"),
    )
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Un panico durante un aggiornamento lascia al massimo una storia incompleta, che la lettura
    // successiva rimette a posto.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
