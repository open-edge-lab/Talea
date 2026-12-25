//! Unico punto da cui Talea avvia git.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::filters::disable_filters;
use crate::locate::GitInstallation;
use crate::process::{self, ProcessError, ProcessLimits, ProcessRequest};
use crate::version::GitVersion;

const READ_LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_secs(30),
    stdout_bytes: 64 * 1024 * 1024,
};

/// Per la storia: di un repository enorme può essere lunga, ma viene elaborata mentre arriva.
const STREAMING_LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_mins(10),
    stdout_bytes: 4 * 1024 * 1024 * 1024,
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
/// `core.fsmonitor` può indicare un programma: in un repository ricevuto da altri basterebbe
/// aprirlo per avviarlo.
const READ_OPTIONS: &[&str] = &[
    "--no-pager",
    "--no-optional-locks",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "color.ui=false",
];

/// Ambiente di ogni lettura.
const READ_VARIABLES: &[(&str, &str)] = &[
    // I messaggi di errore vengono riconosciuti dal testo, quindi servono in inglese.
    ("LC_ALL", "C"),
    ("GIT_TERMINAL_PROMPT", "0"),
    // Un clone parziale scarica da solo gli oggetti mancanti. Una lettura non usa mai la rete.
    ("GIT_NO_LAZY_FETCH", "1"),
    // Se manca, Git for Windows rimette nel PATH le proprie cartelle.
    ("MSYSTEM", "MINGW64"),
    // Un percorso è un nome, non un modello: `*` e `:` non hanno un significato speciale.
    ("GIT_LITERAL_PATHSPECS", "1"),
    // Senza, git consegna la storia un commit alla volta invece che a blocchi.
    ("GIT_FLUSH", "0"),
];

/// Impostazione che vale per un solo comando e prevale su quella del repository.
#[derive(Debug, Clone)]
pub(crate) struct ConfigOverride {
    pub(crate) key: String,
    pub(crate) value: &'static str,
}

/// Comando da eseguire, con ciò che cambia da uno all'altro.
struct Invocation<'a> {
    directory: &'a Path,
    command: &'static str,
    arguments: Vec<OsString>,
    variables: Vec<Variable>,
    input: Vec<u8>,
    limits: ProcessLimits,
}

impl<'a> Invocation<'a> {
    fn new<I>(directory: &'a Path, command: &'static str, arguments: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        Self {
            directory,
            command,
            arguments: arguments.into_iter().map(Into::into).collect(),
            variables: Vec::new(),
            input: Vec::new(),
            limits: READ_LIMITS,
        }
    }

    /// Comando su un repository già riconosciuto.
    fn inside<I>(repository: &'a RepositoryLayout, command: &'static str, arguments: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        Self {
            variables: location_variables(repository),
            ..Self::new(repository.root(), command, arguments)
        }
    }
}

/// Git pronto all'uso. Si può clonare liberamente: le copie condividono la stessa installazione.
#[derive(Debug, Clone)]
pub struct Git {
    installation: Arc<GitInstallation>,
    only_protocol: Arc<str>,
}

impl Git {
    pub fn new(installation: GitInstallation) -> Self {
        Self {
            installation: Arc::new(installation),
            only_protocol: unpredictable_name().into(),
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
        let overrides = disable_filters(self, repository).await?;
        let mut invocation = Invocation::inside(repository, command, arguments);
        invocation.variables.extend(override_variables(&overrides));
        invocation.limits.stdout_bytes = largest_bytes;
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
            arguments: self
                .common_options()
                .chain([command.into()])
                .chain(invocation.arguments)
                .collect(),
            directory: Some(directory),
            set_variables: self
                .common_variables()
                .chain(invocation.variables)
                .collect(),
            removed_variables: REPOSITORY_VARIABLES,
            limits: invocation.limits,
            console: self.installation.reading_console(),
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

    /// Dove cercare i programmi durante una lettura: da nessuna parte.
    ///
    /// Una lettura non ha bisogno di altri programmi, quindi git non ne deve trovare nessuno,
    /// neppure sé stesso. Un file al posto di una cartella non può contenerne, su ogni sistema.
    fn nowhere(&self) -> &OsStr {
        self.installation.executable().as_os_str()
    }

    fn common_options(&self) -> impl Iterator<Item = OsString> {
        let mut no_hooks = OsString::from("core.hooksPath=");
        no_hooks.push(self.nowhere());
        READ_OPTIONS
            .iter()
            .map(OsString::from)
            .chain(["-c".into(), no_hooks])
    }

    fn common_variables(&self) -> impl Iterator<Item = Variable> {
        // Se git è avviato da uno script che ricostruisce il PATH, ogni protocollo resta comunque
        // vietato tranne uno, dal nome casuale. Con un nome fisso, o vuoto, il repository
        // potrebbe definirne uno che si chiama così.
        let only_protocol = OsString::from(&*self.only_protocol);
        READ_VARIABLES
            .iter()
            .map(|(name, value)| (Cow::from(*name), OsString::from(value)))
            .chain([
                ("PATH".into(), self.nowhere().to_owned()),
                ("GIT_EXEC_PATH".into(), self.nowhere().to_owned()),
                ("GIT_ALLOW_PROTOCOL".into(), only_protocol),
            ])
    }
}

/// Nome diverso a ogni avvio, che chi prepara un repository non può conoscere.
fn unpredictable_name() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}

type Variable = (Cow<'static, str>, OsString);

/// Indica a git le cartelle verificate all'apertura, invece di lasciargliele cercare di nuovo: se
/// `.git` venisse sostituito, git finirebbe su dati mai controllati.
fn location_variables(repository: &RepositoryLayout) -> Vec<Variable> {
    match repository {
        RepositoryLayout::Bare { git_dir } => vec![("GIT_DIR".into(), git_dir.into())],
        RepositoryLayout::WorkTree {
            work_tree,
            git_dir,
            common_dir,
        } => vec![
            ("GIT_DIR".into(), git_dir.into()),
            ("GIT_COMMON_DIR".into(), common_dir.into()),
            ("GIT_WORK_TREE".into(), work_tree.into()),
        ],
    }
}

/// Le impostazioni passano dall'ambiente e non da `-c nome=valore`: con un `=` nel nome la seconda
/// forma verrebbe letta in un altro modo.
fn override_variables(overrides: &[ConfigOverride]) -> impl Iterator<Item = Variable> {
    let count = (
        "GIT_CONFIG_COUNT".into(),
        overrides.len().to_string().into(),
    );
    let settings = overrides.iter().enumerate().flat_map(|(index, setting)| {
        [
            (
                format!("GIT_CONFIG_KEY_{index}").into(),
                OsString::from(&setting.key),
            ),
            (
                format!("GIT_CONFIG_VALUE_{index}").into(),
                OsString::from(setting.value),
            ),
        ]
    });
    [count].into_iter().chain(settings)
}
