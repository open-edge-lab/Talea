//! Il posto di chi lavora in rete in un repository.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{NetworkQuestion, QuestionAnswer, Transfer};
use talea_git::RemoteNames;
use tokio::sync::{OwnedMutexGuard, watch};
use tokio_util::sync::CancellationToken;

use super::desk::QuestionDesk;

/// Che cosa si sta per fare.
#[derive(Debug, Clone)]
pub struct NetworkTask {
    pub operation: &'static str,
    /// Nome del remoto, o indirizzo senza password.
    pub remote: String,
    /// Vero per ciò che parte da solo: non disturba, e lascia il posto a chiunque.
    pub is_automatic: bool,
}

/// Lavoro in rete in corso.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetworkActivity {
    /// Operazione che lo ha cominciato.
    pub operation: String,
    pub remote: String,
    pub is_automatic: bool,
    /// Manca finché l'altro computer non risponde.
    pub transfer: Option<Transfer>,
    /// Senza una risposta non va avanti.
    pub question: Option<NetworkQuestion>,
}

/// Un lavoro in rete alla volta, per repository.
#[derive(Debug, Default)]
pub struct NetworkSlot {
    turn: Arc<tokio::sync::Mutex<()>>,
    current: Mutex<Option<Current>>,
    /// Vale per tutte le cartelle collegate: i branch dei remoti sono gli stessi.
    remote_names: Arc<RemoteNames>,
}

#[derive(Debug, Clone)]
struct Current {
    task: NetworkTask,
    interruption: CancellationToken,
    transfer: watch::Receiver<Option<Transfer>>,
    desk: Arc<QuestionDesk>,
}

/// Il posto, finché lo si occupa.
#[derive(Debug)]
pub struct Occupied {
    slot: Arc<NetworkSlot>,
    pub interruption: CancellationToken,
    pub progress: watch::Sender<Option<Transfer>>,
    _turn: OwnedMutexGuard<()>,
}

impl NetworkSlot {
    /// Aspetta il proprio turno. Niente se è un lavoro automatico, e il posto è occupato: ci riproverà più tardi.
    pub async fn occupy(
        self: Arc<Self>,
        task: NetworkTask,
        desk: Arc<QuestionDesk>,
    ) -> Option<Occupied> {
        let turn = Arc::clone(&self.turn);
        let turn = if task.is_automatic {
            turn.try_lock_owned().ok()?
        } else {
            // L'utente non aspetta ciò che non ha chiesto.
            self.interrupt_if(|current| current.task.is_automatic);
            turn.lock_owned().await
        };
        let interruption = CancellationToken::new();
        let (progress, transfer) = watch::channel(None);
        *self.current() = Some(Current {
            task,
            interruption: interruption.clone(),
            transfer,
            desk,
        });
        Some(Occupied {
            slot: self,
            interruption,
            progress,
            _turn: turn,
        })
    }

    pub fn remote_names(&self) -> &Arc<RemoteNames> {
        &self.remote_names
    }

    pub fn activity(&self) -> Option<NetworkActivity> {
        let current = self.current().clone()?;
        let transfer = *current.transfer.borrow();
        Some(NetworkActivity {
            operation: current.task.operation.to_owned(),
            remote: current.task.remote,
            is_automatic: current.task.is_automatic,
            transfer,
            question: current.desk.waiting(),
        })
    }

    pub fn interrupt(&self) {
        self.interrupt_if(|_| true);
    }

    fn interrupt_if(&self, is_chosen: impl FnOnce(&Current) -> bool) {
        if let Some(current) = self.current().as_ref().filter(|current| is_chosen(current)) {
            current.interruption.cancel();
        }
    }

    /// Falso se la domanda non c'è più.
    pub fn answer(&self, question: u64, answer: QuestionAnswer) -> bool {
        let desk = self.current().as_ref().map(|it| Arc::clone(&it.desk));
        desk.is_some_and(|desk| desk.answer(question, answer))
    }

    fn current(&self) -> MutexGuard<'_, Option<Current>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Occupied {
    fn drop(&mut self) {
        // Prima di cedere il turno: chi viene dopo mette il suo.
        *self.slot.current() = None;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use super::{NetworkSlot, NetworkTask};
    use crate::network::desk::QuestionDesk;

    fn task(operation: &'static str, is_automatic: bool) -> NetworkTask {
        NetworkTask {
            operation,
            remote: "origin".to_owned(),
            is_automatic,
        }
    }

    #[tokio::test]
    async fn the_user_does_not_wait_for_what_started_by_itself() {
        let slot = Arc::new(NetworkSlot::default());
        let desk = || Arc::new(QuestionDesk::default());
        let occupy = |operation, is_automatic| {
            Arc::clone(&slot).occupy(task(operation, is_automatic), desk())
        };
        let automatic = occupy("remote.fetch", true).await.unwrap();
        assert!(occupy("remote.fetch", true).await.is_none());
        let interruption = automatic.interruption.clone();
        let leaving = async {
            interruption.cancelled().await;
            drop(automatic);
        };
        let (pull, ()) = tokio::join!(occupy("pull.merge", false), leaving);
        let activity = slot.activity().unwrap();
        assert_eq!(
            (activity.operation.as_str(), activity.is_automatic),
            ("pull.merge", false)
        );

        // Chi arriva dopo aspetta la fine del primo, senza fermarlo.
        let push = occupy("push.branch", false);
        let waited = tokio::time::timeout(Duration::from_millis(30), push).await;
        assert!(waited.is_err());
        let pull = pull.unwrap();
        assert!(!pull.interruption.is_cancelled());
        drop(pull);
        assert!(slot.activity().is_none());
    }
}
