//! Motivi per cui un comando può fallire.

use std::io;

use talea_app::{FoldersError, LoggingError};
use talea_core::OperationError;
use talea_server::{CertificateError, ServiceError, TrustError};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CliError {
    #[error("the Talea data folder is not available")]
    Folders(#[from] FoldersError),
    #[error("logging could not be started")]
    Logging(#[from] LoggingError),
    #[error("a folder given with --root cannot be used")]
    Root(#[source] OperationError),
    #[error("the certificate of the local service is not available")]
    Certificate(#[from] CertificateError),
    #[error("the list of trusted certificates could not be read or changed")]
    Trust(#[from] TrustError),
    #[error(transparent)]
    Service(#[from] ServiceError),
    #[error("Talea is not running on port {port}; start it with `talea serve`")]
    NotRunning { port: u16 },
    #[error("a sign-in link could not be created")]
    SignInLink(#[source] io::Error),
    #[error("the browser could not be opened; use `talea open --print` to get the link")]
    Browser(#[source] io::Error),
    #[error("the asynchronous runtime could not be started")]
    Runtime(#[source] io::Error),
}
