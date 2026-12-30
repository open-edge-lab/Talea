//! Storia di un repository aperto.
//!
//! La prima volta si legge tutta e le righe compaiono mentre arrivano. Poi si leggono solo i
//! commit nuovi: quelli già in memoria non cambiano mai.

mod answers;
mod loaded;
mod paths;
mod query;
mod rows;
mod view;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_core::history::PositionSet;
use talea_core::{ErrorCode, OperationError, References, RepositoryLayout, RepositoryPath, Risk};
use talea_git::{Git, RemoteNames, read_commits_changing, read_history, read_references};
use tokio::sync::watch;
use tokio_util::task::AbortOnDropHandle;

use self::loaded::tips;
pub(crate) use self::loaded::{Loaded, NotYet};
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
    /// I riferimenti si leggono una volta per volta: all'apertura li chiedono in più insieme.
    refreshing: tokio::sync::Mutex<()>,
    /// Un percorso si cerca una volta sola, anche se lo chiedono in più insieme.
    path_search: tokio::sync::Mutex<()>,
}

/// Dove e con cosa leggere la storia.
#[derive(Debug, Clone)]
pub struct HistorySource {
    pub git: Git,
    pub layout: RepositoryLayout,
    pub queue: RepositoryQueue,
    /// Come si chiamano davvero i branch dei remoti.
    pub names: Arc<RemoteNames>,
}

impl History {
    /// Riferimenti su cui è costruita la storia. La prima volta li legge, e avvia la lettura dei
    /// commit.
    pub async fn known_references(
        self: &Arc<Self>,
        source: &HistorySource,
    ) -> Result<Arc<References>, OperationError> {
        if let Some(known) = self.references() {
            return Ok(known);
        }
        let _turn = self.refreshing.lock().await;
        // Nell'attesa può averci già pensato qualcun altro.
        match self.references() {
            Some(known) => Ok(known),
            None => self.follow_references(source.clone()).await,
        }
    }

    /// Rilegge i riferimenti e, se portano a commit nuovi, ne avvia la lettura senza aspettarla.
    pub async fn refresh(
        self: &Arc<Self>,
        source: HistorySource,
    ) -> Result<Arc<References>, OperationError> {
        let _turn = self.refreshing.lock().await;
        self.follow_references(source).await
    }

    async fn follow_references(
        self: &Arc<Self>,
        source: HistorySource,
    ) -> Result<Arc<References>, OperationError> {
        let read = read_references(&source.git, &source.layout);
        let mut references = source.queue.run(Risk::Read, read).await?;
        let branches = &mut references.remote_branches;
        source.names.spell(&source.layout, branches);
        let references = Arc::new(references);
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

    fn references(&self) -> Option<Arc<References>> {
        lock(&self.loaded).references().cloned()
    }

    /// Chiede a git quali commit cambiano un percorso.
    async fn search_path(
        &self,
        source: &HistorySource,
        path: String,
    ) -> Result<(), OperationError> {
        let _turn = self.path_search.lock().await;
        let references = {
            let loaded = lock(&self.loaded);
            match loaded.complete() {
                Ok(references) if loaded.paths.get(&path).is_none() => Arc::clone(references),
                // Già cercato da un altro, oppure la storia è cambiata: chi chiede riproverà.
                _ => return Ok(()),
            }
        };
        let tips = tips(&references);
        let commits = if let Some(inside) = RepositoryPath::parse(path.as_str()) {
            let read = read_commits_changing(&source.git, &source.layout, &tips, &inside);
            source.queue.run(Risk::Read, read).await?
        } else {
            Vec::new()
        };
        let mut loaded = lock(&self.loaded);
        let is_current = loaded
            .complete()
            .is_ok_and(|current| Arc::ptr_eq(current, &references));
        if is_current {
            let mut changing = PositionSet::empty(&loaded.store);
            for commit in commits {
                if let Some(position) = loaded.store.find(commit) {
                    changing.insert(position);
                }
            }
            loaded.paths.add(path, changing);
        }
        Ok(())
    }
}

/// Storia di un repository aperto, con ciò che serve per completarla.
#[derive(Debug)]
pub(crate) struct HistoryReader {
    history: Arc<History>,
    source: HistorySource,
}

impl HistoryReader {
    /// Avvia la lettura della storia, se è la prima volta.
    pub async fn start(
        history: Arc<History>,
        source: HistorySource,
    ) -> Result<Self, OperationError> {
        history.known_references(&source).await?;
        Ok(Self { history, source })
    }

    /// Risponde appena la storia letta finora basta, cioè quando `answer` riesce.
    pub async fn answer<T: Send + 'static>(
        &self,
        answer: impl Fn(&mut Loaded) -> Result<T, NotYet> + Clone + Send + 'static,
    ) -> Result<T, OperationError> {
        let mut progress = self.history.progress.subscribe();
        loop {
            progress.mark_unchanged();
            match self.attempt(answer.clone()).await? {
                Ok(answer) => return Ok(answer),
                Err(NotYet::PathNotSearched(path)) => {
                    self.history.search_path(&self.source, path).await?;
                }
                Err(NotYet::Reading) => {
                    progress.changed().await.map_err(|error| stopped(&error))?;
                }
            }
        }
    }

    /// I calcoli su una storia lunga impegnano il processore: girano fuori dai thread che servono
    /// le altre richieste.
    async fn attempt<T: Send + 'static>(
        &self,
        answer: impl Fn(&mut Loaded) -> Result<T, NotYet> + Send + 'static,
    ) -> Result<Result<T, NotYet>, OperationError> {
        let history = Arc::clone(&self.history);
        let answered = tokio::task::spawn_blocking(move || {
            let mut loaded = lock(&history.loaded);
            loaded.check()?;
            Ok(answer(&mut loaded))
        });
        answered.await.unwrap_or_else(|error| Err(stopped(&error)))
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
