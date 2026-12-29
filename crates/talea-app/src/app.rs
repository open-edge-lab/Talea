//! Esecuzione delle operazioni per conto delle interfacce.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use talea_core::{AppError, ErrorCode, OperationError, RepositoryId, RequestId, Risk};
use talea_git::{Origin, on_behalf_of};
use tokio::task::JoinError;
use tokio_util::task::{AbortOnDropHandle, TaskTracker};
use tracing::Instrument;

use crate::operation::{Operation, OperationVisitor};
use crate::operations;
use crate::parts::AppParts;
use crate::state::AppState;
use crate::watch::RepositoryWatch;

/// Punto di ingresso di tutte le interfacce.
#[derive(Debug)]
pub struct App {
    registry: Registry,
    state: Arc<AppState>,
    requests: RequestCounter,
    /// Modifiche in corso.
    changes: TaskTracker,
}

/// Quanto si aspetta una modifica in corso prima di chiudere Talea. Dopo, git finisce comunque il suo comando
/// e le modifiche messe da parte vengono proposte alla prossima apertura.
const EXIT_PATIENCE: Duration = Duration::from_secs(30);

impl App {
    pub fn new(parts: AppParts) -> Self {
        let mut registry = Registry::default();
        operations::visit_all(&mut registry);
        Self {
            registry,
            state: Arc::new(AppState::new(parts)),
            requests: RequestCounter::starting_at(SystemTime::now()),
            changes: TaskTracker::new(),
        }
    }

    /// Aspetta che finiscano le modifiche in corso. Da chiamare prima di chiudere Talea: molte hanno più di
    /// un passo, e fermandosi in mezzo lascerebbero delle modifiche locali da parte.
    pub async fn finish_changes(&self) {
        self.changes.close();
        // Un server può non rispondere più. Ciò che è già arrivato non si perde.
        self.state.repositories().interrupt_networks();
        self.state.accounts().interrupt();
        let everything =
            async { tokio::join!(self.changes.wait(), self.state.accounts().finish_renewals()) };
        if tokio::time::timeout(EXIT_PATIENCE, everything)
            .await
            .is_err()
        {
            tracing::warn!("closing while something is still running");
        }
    }

    /// Esegue un'operazione, identificata dal nome, con input e output in JSON.
    pub async fn call(&self, name: &str, input: Value) -> Result<Value, AppError> {
        let request_id = self.next_request_id();
        let Some(operation) = self.registry.0.get(name) else {
            let error = OperationError::new(
                ErrorCode::OperationUnknown,
                format!("there is no operation named {name:?}"),
            );
            return Err(error.for_request(request_id));
        };
        let span = tracing::info_span!("operation", name = operation.name, %request_id);
        let started = Instant::now();
        let origin = Origin {
            operation: operation.name,
            request: request_id.clone(),
        };
        let work = (operation.run)(Arc::clone(&self.state), input);
        let work = on_behalf_of(origin, work).instrument(span.clone());
        #[cfg(test)]
        let work = talea_git::faults::carried(work);
        let result = operation.start(work, &self.changes).await;
        let elapsed_ms = started.elapsed().as_millis();
        span.in_scope(|| match &result {
            Ok(_) => tracing::info!(elapsed_ms, "operation completed"),
            Err(error) => {
                tracing::warn!(elapsed_ms, code = ?error.code, "operation failed");
                // Può contenere nomi di file e ciò che ha scritto un hook: solo per chi lo chiede.
                tracing::debug!(detail = error.detail, "details of the failure");
            }
        });
        result.map_err(|error| error.for_request(request_id))
    }

    /// Comincia a osservare un repository aperto.
    pub async fn watch(&self, id: &RepositoryId) -> Result<RepositoryWatch, AppError> {
        let watch = async {
            let repository = self.state.repository(id).await?;
            repository.watch().watch(repository.layout()).await
        };
        watch.await.map_err(|error| {
            let error = error.for_request(self.next_request_id());
            tracing::warn!(request_id = %error.request_id, code = ?error.code, "repository not watched");
            error
        })
    }

    /// Identificatore per una richiesta che un'interfaccia rifiuta prima di eseguirla.
    pub fn next_request_id(&self) -> RequestId {
        self.requests.next()
    }
}

type Outcome = Result<Value, OperationError>;
type RunningOperation = Pin<Box<dyn Future<Output = Outcome> + Send>>;

#[derive(Debug)]
struct RegisteredOperation {
    name: &'static str,
    risk: Risk,
    run: fn(Arc<AppState>, Value) -> RunningOperation,
}

impl RegisteredOperation {
    /// Esegue il lavoro dell'operazione in un'attività propria: un errore di programmazione al suo interno
    /// diventa un errore interno e non ferma Talea.
    async fn start(
        &self,
        work: impl Future<Output = Outcome> + Send + 'static,
        changes: &TaskTracker,
    ) -> Outcome {
        let finished = match self.risk {
            // Se nessuno aspetta più la risposta, continuare a leggere è solo lavoro sprecato.
            Risk::Read => AbortOnDropHandle::new(tokio::spawn(work)).await,
            // Una modifica iniziata va sempre fino in fondo, anche se la finestra si chiude.
            Risk::LocalWrite | Risk::Remote | Risk::Destructive => changes.spawn(work).await,
        };
        finished.unwrap_or_else(|error| Err(interrupted(&error)))
    }
}

fn interrupted(error: &JoinError) -> OperationError {
    let detail = if error.is_panic() {
        "the operation panicked"
    } else {
        "the operation was stopped"
    };
    OperationError::new(ErrorCode::Internal, detail)
}

/// Operazioni disponibili, per nome.
#[derive(Debug, Default)]
struct Registry(BTreeMap<&'static str, RegisteredOperation>);

impl OperationVisitor for Registry {
    fn visit<O: Operation>(&mut self) {
        let operation = RegisteredOperation {
            name: O::NAME,
            risk: O::RISK,
            run: |state, input| Box::pin(run::<O>(state, input)),
        };
        let replaced = self.0.insert(O::NAME, operation);
        debug_assert!(replaced.is_none(), "two operations are named {}", O::NAME);
    }
}

/// Converte l'input, esegue l'operazione e converte l'output.
async fn run<O: Operation>(state: Arc<AppState>, input: Value) -> Outcome {
    let operation: O = serde_json::from_value(input).map_err(|error| {
        OperationError::new(
            ErrorCode::OperationInputInvalid,
            format!("{}: {error}", O::NAME),
        )
    })?;
    let output = operation.run(&state).await?;
    serde_json::to_value(output).map_err(|error| {
        OperationError::new(ErrorCode::Internal, format!("{} output: {error}", O::NAME))
    })
}

/// Genera identificatori diversi per ogni richiesta e per ogni avvio di Talea.
#[derive(Debug)]
struct RequestCounter {
    session: u64,
    next: AtomicU64,
}

impl RequestCounter {
    fn starting_at(now: SystemTime) -> Self {
        // Con l'orologio del PC prima del 1970 gli identificatori restano comunque distinti
        // all'interno della stessa esecuzione.
        let session = now
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        Self {
            session,
            next: AtomicU64::new(1),
        }
    }

    fn next(&self) -> RequestId {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        RequestId::new(format!("{:x}-{number}", self.session))
    }
}

#[cfg(test)]
mod tests;
