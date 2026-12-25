//! Unico punto da cui Talea avvia git.

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::error::GitError;
use crate::locate::GitInstallation;
use crate::process::{self, ProcessError, ProcessLimits, ProcessRequest};
use crate::version::GitVersion;

const READ_LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_secs(30),
    stdout_bytes: 64 * 1024 * 1024,
};

/// Variabili che legano git a un repository preciso.
///
/// Sono presenti quando Talea parte da un hook o da un alias di git: ereditarle farebbe lavorare
/// ogni comando sul repository sbagliato.
const REPOSITORY_VARIABLES: &[&str] = &[
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

/// Opzioni globali di ogni lettura.
///
/// `core.fsmonitor` può indicare un programma da eseguire: in un repository scaricato da altri
/// basterebbe aprirlo per avviare codice non fidato.
const READ_OPTIONS: &[&str] = &[
    "--no-pager",
    "--no-optional-locks",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "color.ui=false",
];

/// Git pronto all'uso. Si può clonare liberamente: le copie condividono la stessa installazione.
#[derive(Debug, Clone)]
pub struct Git {
    installation: Arc<GitInstallation>,
}

impl Git {
    pub fn new(installation: GitInstallation) -> Self {
        Self {
            installation: Arc::new(installation),
        }
    }

    pub fn version(&self) -> GitVersion {
        self.installation.version()
    }

    /// Esegue un comando che non modifica il repository e ne restituisce l'output.
    ///
    /// Se il chiamante abbandona l'attesa, git viene chiuso.
    pub async fn read<I>(
        &self,
        directory: &Path,
        command: &'static str,
        arguments: I,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        let arguments = READ_OPTIONS
            .iter()
            .map(OsString::from)
            .chain([OsString::from(command)])
            .chain(arguments.into_iter().map(Into::into))
            .collect();
        let started = Instant::now();
        let output = process::run(ProcessRequest {
            program: self.installation.executable(),
            arguments,
            directory: Some(directory),
            set_variables: vec![
                ("PATH", self.installation.path().to_owned()),
                // I messaggi di errore vengono riconosciuti dal testo, quindi servono in inglese.
                ("LC_ALL", "C".into()),
                ("GIT_TERMINAL_PROMPT", "0".into()),
            ],
            removed_variables: REPOSITORY_VARIABLES,
            limits: READ_LIMITS,
        })
        .await
        .map_err(|error| match error {
            // Il sistema non distingue sempre un programma mancante da una cartella mancante.
            ProcessError::Start(_) if !directory.is_dir() => GitError::MissingDirectory {
                directory: directory.to_owned(),
            },
            error => GitError::from_process(command, error),
        })?;
        tracing::debug!(
            command,
            exit_code = output.status.code(),
            elapsed_ms = started.elapsed().as_millis(),
            "git finished"
        );
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(GitError::Failed {
                command: command.to_owned(),
                exit_code: output.status.code(),
                stderr: output.stderr,
            })
        }
    }
}
