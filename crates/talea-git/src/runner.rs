//! Unico punto da cui Talea avvia git.

mod answer;
mod change_settings;
mod changing;
mod changing_git;
mod invocation;
mod locks;
mod protections;
mod reading;
mod watch;

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use talea_core::RepositoryLayout;

pub(crate) use self::answer::Answer;
pub use self::changing_git::{ChangingGit, Reach};
pub(crate) use self::invocation::ConfigOverride;
use self::invocation::{Invocation, Programs};
use self::protections::{Protections, REPOSITORY_VARIABLES};
pub use self::reading::Reading;
pub use self::watch::Consent;
use self::watch::Watch;
use crate::error::GitError;
use crate::locate::GitInstallation;
use crate::process::{self, Bond, Console, ProcessError, ProcessRequest};
use crate::version::GitVersion;

/// Git pronto all'uso. Si può clonare liberamente: le copie condividono la stessa installazione.
#[derive(Debug, Clone)]
pub struct Git {
    installation: Arc<GitInstallation>,
    protections: Protections,
    permissions: Arc<Permissions>,
    /// Solo durante una modifica.
    watch: Option<Arc<Watch>>,
}

/// Che cosa possono fare i comandi. Se cambia, le copie se ne accorgono.
#[derive(Debug, Default)]
struct Permissions {
    /// Programmi del repository che possono partire. Si possono solo togliere.
    filters: AtomicBool,
    hooks: AtomicBool,
    /// Vero dopo aver controllato che seguire le cartelle rinominate non copre altri file.
    followed_folders: AtomicBool,
}

impl Git {
    pub fn installation(&self) -> &GitInstallation {
        &self.installation
    }

    pub fn new(installation: GitInstallation) -> Self {
        Self {
            installation: Arc::new(installation),
            protections: Protections::new(),
            permissions: Arc::default(),
            watch: None,
        }
    }

    /// Copia che, confrontando i file di lavoro, avvia i programmi con cui il repository li
    /// converte, come Git LFS.
    ///
    /// Solo per i repository di cui l'utente ha detto di fidarsi.
    #[must_use]
    pub fn running_filters(&self) -> Self {
        let permissions = Permissions {
            filters: true.into(),
            ..Permissions::default()
        };
        self.with(permissions)
    }

    /// Copia che non avvia i filtri, per leggere una cartella con una configurazione diversa.
    #[must_use]
    pub fn without_filters(&self) -> Self {
        self.with(Permissions::default())
    }

    fn with(&self, permissions: Permissions) -> Self {
        Self {
            permissions: Arc::new(permissions),
            watch: None,
            ..self.clone()
        }
    }

    fn runs_filters(&self) -> bool {
        self.permissions.filters.load(Ordering::Relaxed)
    }

    fn runs_hooks(&self) -> bool {
        self.permissions.hooks.load(Ordering::Relaxed)
    }

    fn follows_folders(&self) -> bool {
        self.permissions.followed_folders.load(Ordering::Relaxed)
    }

    pub fn version(&self) -> GitVersion {
        self.installation.version()
    }

    /// Prepara un comando che non modifica il repository.
    pub fn reading<'a, I>(
        &'a self,
        repository: &'a RepositoryLayout,
        command: &'static str,
        arguments: I,
    ) -> Reading<'a>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        Reading {
            git: self,
            repository,
            invocation: Invocation::inside(repository, command, arguments),
            opens_work_files: false,
        }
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
        let invocation = Invocation::new(directory, command, arguments);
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
                .chain(self.installation.variables())
                .chain(invocation.variables)
                .collect(),
            removed_variables: REPOSITORY_VARIABLES,
            limits: invocation.limits,
            console: match invocation.programs {
                Programs::Unreachable => self.installation.reading_console(),
                Programs::Filters => Console::Hidden,
            },
            bond: Bond::Tied,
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
