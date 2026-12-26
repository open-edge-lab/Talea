//! Turni di accesso a un repository.

use std::sync::Arc;

use talea_core::Risk;
use tokio::sync::{OwnedRwLockWriteGuard, RwLock};

/// Coda di un repository: una modifica alla volta, letture insieme.
///
/// Git protegge già i propri file; la coda evita che una lettura mostri lo stato intermedio di
/// una modifica composta da più comandi. Chi arriva prima passa prima.
#[derive(Debug, Clone, Default)]
pub struct RepositoryQueue(Arc<RwLock<()>>);

impl RepositoryQueue {
    /// Esegue `work` quando è il suo turno. Il turno dipende dal rischio dell'operazione, così
    /// una modifica non può presentarsi per errore come lettura.
    pub async fn run<T>(&self, risk: Risk, work: impl Future<Output = T>) -> T {
        match risk {
            Risk::Read => {
                let _turn = self.0.read().await;
                work.await
            }
            Risk::LocalWrite | Risk::Remote | Risk::Destructive => {
                let _turn = self.0.write().await;
                work.await
            }
        }
    }

    /// Turno per una modifica composta da più passi: dura finché il valore restituito esiste.
    pub async fn change_turn(&self) -> OwnedRwLockWriteGuard<()> {
        Arc::clone(&self.0).write_owned().await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use talea_core::Risk;
    use tokio::sync::Barrier;

    use super::RepositoryQueue;

    #[tokio::test]
    async fn reads_run_together() {
        let queue = RepositoryQueue::default();
        // Ogni lettura finisce solo quando anche l'altra è iniziata.
        let both_started = Barrier::new(2);
        let read = || queue.run(Risk::Read, both_started.wait());

        let reads = async { tokio::join!(read(), read()) };

        assert!(
            tokio::time::timeout(Duration::from_secs(5), reads)
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn changes_run_one_at_a_time_whatever_their_risk() {
        let queue = RepositoryQueue::default();
        let running = AtomicUsize::new(0);
        let change = |risk| {
            queue.run(risk, async {
                assert_eq!(running.fetch_add(1, Ordering::SeqCst), 0);
                tokio::time::sleep(Duration::from_millis(5)).await;
                running.fetch_sub(1, Ordering::SeqCst);
            })
        };

        tokio::join!(
            change(Risk::LocalWrite),
            change(Risk::Remote),
            change(Risk::Destructive)
        );
    }
}
