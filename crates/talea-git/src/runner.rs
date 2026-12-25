//! Unico punto da cui Talea avvia git.

mod invocation;
mod protections;

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use talea_core::RepositoryLayout;

pub(crate) use self::invocation::ConfigOverride;
use self::invocation::{Invocation, Programs, READ_LIMITS, STREAMING_LIMITS, override_variables};
use self::protections::{Protections, REPOSITORY_VARIABLES};
use crate::error::GitError;
use crate::filters::disable_filters;
use crate::locate::GitInstallation;
use crate::process::{self, Console, ProcessError, ProcessRequest};
use crate::version::GitVersion;

/// Git pronto all'uso. Si può clonare liberamente: le copie condividono la stessa installazione.
#[derive(Debug, Clone)]
pub struct Git {
    installation: Arc<GitInstallation>,
    protections: Protections,
    runs_filters: bool,
}

impl Git {
    pub fn new(installation: GitInstallation) -> Self {
        Self {
            installation: Arc::new(installation),
            protections: Protections::new(),
            runs_filters: false,
        }
    }

    /// Copia che, confrontando i file di lavoro, avvia i programmi con cui il repository li
    /// converte, come Git LFS.
    ///
    /// Solo per i repository di cui l'utente ha detto di fidarsi.
    #[must_use]
    pub fn running_filters(&self) -> Self {
        Self {
            runs_filters: true,
            ..self.clone()
        }
    }

    pub fn version(&self) -> GitVersion {
        self.installation.version()
    }

    /// Cerca un repository a partire da una cartella qualsiasi.
    pub(crate) async fn search<I>(
        &self,
        directory: &Path,
        command: &'static str,
        arguments: I,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.read_all(Invocation::new(directory, command, arguments))
            .await
    }

    /// Esegue un comando che non modifica il repository e ne restituisce l'output.
    ///
    /// Se il chiamante abbandona l'attesa, git viene chiuso.
    pub async fn read<I>(
        &self,
        repository: &RepositoryLayout,
        command: &'static str,
        arguments: I,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.read_all(Invocation::inside(repository, command, arguments))
            .await
    }

    /// Come [`Self::read`], per un output lungo: lo consegna a pezzi mentre arriva.
    ///
    /// `input` arriva al comando come testo, per esempio un elenco troppo lungo per gli argomenti.
    pub(crate) async fn read_streaming<I>(
        &self,
        repository: &RepositoryLayout,
        command: &'static str,
        arguments: I,
        input: Vec<u8>,
        receive: impl FnMut(&[u8]),
    ) -> Result<(), GitError>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        let invocation = Invocation {
            input,
            limits: STREAMING_LIMITS,
            ..Invocation::inside(repository, command, arguments)
        };
        self.run(invocation, receive).await
    }

    /// Come [`Self::read`], per i comandi che confrontano il contenuto dei file di lavoro.
    pub async fn read_content<I>(
        &self,
        repository: &RepositoryLayout,
        command: &'static str,
        arguments: I,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.read_content_up_to(READ_LIMITS.stdout_bytes, repository, command, arguments)
            .await
    }

    /// Come [`Self::read_content`], ma rinuncia se l'output supera `largest_bytes`.
    pub(crate) async fn read_content_up_to<I>(
        &self,
        largest_bytes: u64,
        repository: &RepositoryLayout,
        command: &'static str,
        arguments: I,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        let mut invocation = Invocation::inside(repository, command, arguments);
        if self.runs_filters {
            invocation.programs = Programs::Filters;
        } else {
            let overrides = disable_filters(self, repository).await?;
            invocation.variables.extend(override_variables(&overrides));
        }
        invocation.limits.stdout_bytes = largest_bytes;
        self.read_all(invocation).await
    }

    /// Come [`Self::read`], per i comandi che ricevono dati da elaborare.
    pub(crate) async fn read_about(
        &self,
        repository: &RepositoryLayout,
        command: &'static str,
        arguments: &[&str],
        input: Vec<u8>,
    ) -> Result<Vec<u8>, GitError> {
        let invocation = Invocation {
            input,
            limits: STREAMING_LIMITS,
            ..Invocation::inside(repository, command, arguments)
        };
        self.read_all(invocation).await
    }

    /// Come [`Self::read`], ma rinuncia se l'output supera `largest_bytes`.
    pub(crate) async fn read_up_to<I>(
        &self,
        largest_bytes: u64,
        repository: &RepositoryLayout,
        command: &'static str,
        arguments: I,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        let mut invocation = Invocation::inside(repository, command, arguments);
        invocation.limits.stdout_bytes = largest_bytes;
        self.read_all(invocation).await
    }

    async fn read_all(&self, invocation: Invocation<'_>) -> Result<Vec<u8>, GitError> {
        let mut output = Vec::new();
        self.run(invocation, |part| output.extend_from_slice(part))
            .await?;
        Ok(output)
    }

    async fn run(
        &self,
        invocation: Invocation<'_>,
        receive: impl FnMut(&[u8]),
    ) -> Result<(), GitError> {
        let Invocation {
            directory, command, ..
        } = invocation;
        let started = Instant::now();
        let request = ProcessRequest {
            program: self.installation.executable(),
            arguments: Protections::options(&self.installation)
                .chain([command.into()])
                .chain(invocation.arguments)
                .collect(),
            directory: Some(directory),
            set_variables: self
                .protections
                .variables(&self.installation, invocation.programs)
                .chain(invocation.variables)
                .collect(),
            removed_variables: REPOSITORY_VARIABLES,
            limits: invocation.limits,
            console: match invocation.programs {
                Programs::Unreachable => self.installation.reading_console(),
                Programs::Filters => Console::Hidden,
            },
            input: invocation.input,
        };
        // In un'allocazione a sé: è grande, e chi legge più cose insieme ne tiene diverse.
        let finished = Box::pin(process::run_streaming(request, receive))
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
            exit_code = finished.status.code(),
            elapsed_ms = started.elapsed().as_millis(),
            "git finished"
        );
        if finished.status.success() {
            Ok(())
        } else {
            Err(GitError::Failed {
                command: command.to_owned(),
                exit_code: finished.status.code(),
                stderr: finished.stderr,
            })
        }
    }
}
