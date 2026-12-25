//! Descrizione di un comando di git da eseguire.

use std::borrow::Cow;
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use talea_core::RepositoryLayout;

use crate::process::ProcessLimits;

pub const READ_LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_secs(30),
    stdout_bytes: 64 * 1024 * 1024,
};

/// Per la storia: di un repository enorme può essere lunga, ma viene elaborata mentre arriva.
pub const STREAMING_LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_mins(10),
    stdout_bytes: 4 * 1024 * 1024 * 1024,
};

pub type Variable = (Cow<'static, str>, OsString);

/// Impostazione che vale per un solo comando e prevale su quella del repository.
#[derive(Debug, Clone)]
pub struct ConfigOverride {
    pub key: String,
    pub value: &'static str,
}

/// Altri programmi che git può avviare durante un comando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Programs {
    /// Nessuno: git non ne trova.
    Unreachable,
    /// Quelli con cui il repository converte i file. Hook e `core.fsmonitor` restano spenti.
    Filters,
}

/// Comando da eseguire, con ciò che cambia da uno all'altro.
pub struct Invocation<'a> {
    pub directory: &'a Path,
    pub command: &'static str,
    pub arguments: Vec<OsString>,
    pub variables: Vec<Variable>,
    pub input: Vec<u8>,
    pub limits: ProcessLimits,
    pub programs: Programs,
}

impl<'a> Invocation<'a> {
    pub fn new<I>(directory: &'a Path, command: &'static str, arguments: I) -> Self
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
            programs: Programs::Unreachable,
        }
    }

    /// Comando su un repository già riconosciuto.
    pub fn inside<I>(repository: &'a RepositoryLayout, command: &'static str, arguments: I) -> Self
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
pub fn override_variables(overrides: &[ConfigOverride]) -> impl Iterator<Item = Variable> {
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
