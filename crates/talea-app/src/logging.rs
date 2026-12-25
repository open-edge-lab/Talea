//! Log strutturati su file, con un riepilogo leggibile sul terminale.

use std::io::IsTerminal;
use std::panic;
use std::path::Path;

use thiserror::Error;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{InitError, RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::{SubscriberInitExt, TryInitError};
use tracing_subscriber::{EnvFilter, Layer, fmt};

/// Variabile d'ambiente con il livello di dettaglio, per esempio `talea=debug`.
const LEVEL_VARIABLE: &str = "TALEA_LOG";
const DEFAULT_LEVEL: &str = "warn,talea=info";
const DAYS_KEPT: usize = 14;

#[derive(Debug, Error)]
pub enum LoggingError {
    #[error("the log file could not be created")]
    File(#[from] InitError),
    #[error("logging was already started")]
    AlreadyStarted(#[from] TryInitError),
}

/// Da tenere fino alla fine del programma: alla chiusura scrive su disco gli ultimi messaggi.
#[derive(Debug)]
pub struct LogGuard {
    _worker: WorkerGuard,
}

/// Avvia i log. `process_name` distingue i file della finestra da quelli del servizio.
pub fn start_logging(folder: &Path, process_name: &str) -> Result<LogGuard, LoggingError> {
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(process_name)
        .filename_suffix("log")
        .max_log_files(DAYS_KEPT)
        .build(folder)?;
    let (file, worker) = tracing_appender::non_blocking(file);
    tracing_subscriber::registry()
        .with(
            fmt::layer()
                .json()
                .flatten_event(true)
                .with_writer(file)
                .with_filter(level()),
        )
        .with(
            fmt::layer()
                .compact()
                .with_ansi(std::io::stderr().is_terminal())
                .with_writer(std::io::stderr)
                .with_filter(level()),
        )
        .try_init()?;
    log_panics();
    Ok(LogGuard { _worker: worker })
}

fn level() -> EnvFilter {
    EnvFilter::try_from_env(LEVEL_VARIABLE).unwrap_or_else(|_| EnvFilter::new(DEFAULT_LEVEL))
}

/// Porta nei log anche gli errori di programmazione, che di norma vanno solo sul terminale.
fn log_panics() {
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |details| {
        tracing::error!(%details, "unexpected panic");
        default_hook(details);
    }));
}
