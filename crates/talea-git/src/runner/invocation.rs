//! Descrizione di un comando di git da eseguire.

use std::borrow::Cow;
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use talea_core::{CommitId, RepositoryLayout};

use crate::process::ProcessLimits;
use crate::work_file::is_link;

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
#[derive(Debug)]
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

    /// Fa lavorare git come se il repository non avesse una cartella di lavoro.
    ///
    /// Altrimenti, per ogni file di un commit, cercherebbe un `.gitattributes` sul disco nella
    /// cartella con quel nome: su Windows può essere `\\server\cartella`, e git contatterebbe quel
    /// server. Dalla 2.41 git legge quei file dal commit stesso; prima non ne tiene conto.
    pub fn ignore_disk(&mut self, commit: CommitId) {
        self.variables.retain(|(name, _)| name != WORK_TREE);
        let is_bare = ConfigOverride {
            key: "core.bare".to_owned(),
            value: "true",
        };
        self.variables.extend(override_variables(&[is_bare]));
        self.variables.extend([
            ("GIT_IMPLICIT_WORK_TREE".into(), "0".into()),
            ("GIT_ATTR_SOURCE".into(), commit.to_string().into()),
        ]);
    }
}

const WORK_TREE: &str = "GIT_WORK_TREE";

/// Indica a git le cartelle verificate all'apertura, invece di lasciargliele cercare di nuovo: se
/// `.git` venisse sostituito, git finirebbe su dati mai controllati.
pub fn location_variables(repository: &RepositoryLayout) -> Vec<Variable> {
    match repository {
        RepositoryLayout::Bare { git_dir } => vec![("GIT_DIR".into(), git_dir.into())],
        RepositoryLayout::WorkTree {
            work_tree,
            git_dir,
            common_dir,
        } => vec![
            ("GIT_DIR".into(), git_dir.into()),
            ("GIT_COMMON_DIR".into(), common_dir.into()),
            (WORK_TREE.into(), work_tree.into()),
        ],
    }
}

/// Di solito git trova da sé le cartelle, come dal terminale. Indicargliele sarebbe più prudente, ma le
/// erediterebbero gli hook, e i comandi di git che lanciano in altri repository sbaglierebbero posto.
pub fn location_if_needed(repository: &RepositoryLayout) -> Vec<Variable> {
    let is_found = repository
        .work_tree()
        .is_some_and(|work_tree| is_found_as_it_is(&work_tree.join(".git")));
    if is_found {
        Vec::new()
    } else {
        location_variables(repository)
    }
}

/// Falso se `.git` manca, o se porta ai dati di git attraverso un collegamento. Su Windows un percorso come
/// `../altro` partirebbe allora dal collegamento, invece che da dove si trovano davvero: git includerebbe
/// delle impostazioni diverse da quelle che l'utente ha visto.
fn is_found_as_it_is(place: &Path) -> bool {
    let Ok(found) = place.symlink_metadata() else {
        return false;
    };
    if !cfg!(windows) || found.is_dir() {
        return true;
    }
    // In una cartella collegata è un file, che dice dove sono.
    let content = std::fs::read_to_string(place).unwrap_or_default();
    let target = content.trim_end().strip_prefix("gitdir: ");
    let folder = place.parent().unwrap_or(place);
    target.is_some_and(|target| !folder.join(target).ancestors().any(is_link))
}

/// Come va scritta una cartella dove git se ne aspetta un elenco, separato da `:` o, su Windows, da `;`.
pub fn listed(folder: &Path) -> OsString {
    let separator = if cfg!(windows) { ';' } else { ':' };
    match folder.to_str() {
        Some(name) if name.contains(separator) => {
            let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
            format!("\"{escaped}\"").into()
        }
        _ => folder.into(),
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
