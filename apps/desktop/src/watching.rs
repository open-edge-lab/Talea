//! Avvisi alla finestra quando cambia il repository che sta mostrando.

use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_app::{App, RepositoryChange};
use talea_core::{AppError, RepositoryId};
use tauri::State;
use tauri::ipc::Channel;
use tokio::task::AbortHandle;

/// Osservazione in corso. La finestra mostra un repository alla volta: una nuova sostituisce la
/// precedente, anche quando la pagina viene ricaricata senza poterla chiudere.
#[derive(Debug, Default)]
pub struct CurrentWatch(Mutex<Current>);

#[derive(Debug, Default)]
struct Current {
    /// Numero dell'ultima osservazione iniziata.
    number: u32,
    task: Option<AbortHandle>,
}

impl Current {
    fn stop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl CurrentWatch {
    fn lock(&self) -> MutexGuard<'_, Current> {
        // Un panico altrove non lascia questi due valori a metà.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Comincia a inviare le novità di un repository. Restituisce il numero con cui smettere.
#[tauri::command]
pub async fn watch_repository(
    app: State<'_, App>,
    current: State<'_, CurrentWatch>,
    repository: RepositoryId,
    changes: Channel<RepositoryChange>,
) -> Result<u32, AppError> {
    let mut watch = app.watch(&repository).await?;
    let task = tokio::spawn(async move {
        while let Some(change) = watch.changed().await {
            if let Err(error) = changes.send(change) {
                tracing::debug!(%error, "the window no longer listens");
                break;
            }
        }
    });
    let mut current = current.lock();
    current.stop();
    current.number = current.number.wrapping_add(1);
    current.task = Some(task.abort_handle());
    Ok(current.number)
}

/// Smette di osservare, se nel frattempo non è già cominciata un'altra osservazione.
#[tauri::command]
// Tauri consegna lo stato dei comandi per valore.
#[allow(clippy::needless_pass_by_value)]
pub fn unwatch_repository(current: State<'_, CurrentWatch>, number: u32) {
    let mut current = current.lock();
    if current.number == number {
        current.stop();
    }
}
