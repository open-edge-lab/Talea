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
];

/// Impostazione che vale per un solo comando e prevale su quella del repository.
#[derive(Debug, Clone)]
pub(crate) struct ConfigOverride {
    pub(crate) key: String,
    pub(crate) value: &'static str,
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
        self.run(directory, command, arguments, Vec::new()).await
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
        self.run(
            repository.root(),
            command,
            arguments,
            location_variables(repository),
        )
        .await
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
        let overrides = disable_filters(self, repository).await?;
        let mut variables = location_variables(repository);
        variables.extend(override_variables(&overrides));
        self.run(repository.root(), command, arguments, variables)
            .await
    }

    async fn run<I>(
        &self,
        directory: &Path,
        command: &'static str,
        arguments: I,
        variables: Vec<Variable>,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        let started = Instant::now();
        let output = process::run(ProcessRequest {
            program: self.installation.executable(),
            arguments: self
                .common_options()
                .chain([command.into()])
                .chain(arguments.into_iter().map(Into::into))
                .collect(),
            directory: Some(directory),
            set_variables: self.common_variables().chain(variables).collect(),
            removed_variables: REPOSITORY_VARIABLES,
            limits: READ_LIMITS,
            console: self.installation.reading_console(),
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
