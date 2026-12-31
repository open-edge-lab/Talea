//! Ciò che impedisce a un repository di farsi eseguire mentre lo si legge.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::Arc;

use super::invocation::{Programs, Variable};
use crate::locate::GitInstallation;

/// Variabili che legano git a un repository preciso, o ne cambiano le risposte.
///
/// Sono presenti quando Talea parte da un hook o da un alias di git: ereditarle farebbe lavorare
/// ogni comando sul repository sbagliato.
pub const REPOSITORY_VARIABLES: &[&str] = &[
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_ATTR_SOURCE",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    // Prevale sulle opzioni di un confronto, che Talea poi non saprebbe leggere.
    "GIT_DIFF_OPTS",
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
    // Se manca, Git for Windows rimette nel PATH le proprie cartelle.
    ("MSYSTEM", "MINGW64"),
    // Un percorso è un nome, non un modello: `*` e `:` non hanno un significato speciale.
    ("GIT_LITERAL_PATHSPECS", "1"),
    // Senza, git consegna la storia un commit alla volta invece che a blocchi.
    ("GIT_FLUSH", "0"),
];

/// Protezioni comuni a ogni comando di questa installazione di git.
#[derive(Debug, Clone)]
pub struct Protections {
    only_protocol: Arc<str>,
}

impl Protections {
    pub fn new() -> Self {
        Self {
            only_protocol: unpredictable_name().into(),
        }
    }

    /// Dove cercare i programmi durante una lettura: da nessuna parte.
    ///
    /// Una lettura non ha bisogno di altri programmi, quindi git non ne deve trovare nessuno,
    /// neppure sé stesso. Un file al posto di una cartella non può contenerne, su ogni sistema.
    fn nowhere(git: &GitInstallation) -> &OsStr {
        git.executable().as_os_str()
    }

    pub fn options(git: &GitInstallation) -> impl Iterator<Item = OsString> {
        let options = READ_OPTIONS.iter().map(OsString::from);
        options.chain(Self::no_hooks(git))
    }

    /// Opzioni con cui git non trova alcun hook.
    pub fn no_hooks(git: &GitInstallation) -> [OsString; 2] {
        let mut no_hooks = OsString::from("core.hooksPath=");
        no_hooks.push(Self::nowhere(git));
        ["-c".into(), no_hooks]
    }

    pub fn variables(
        &self,
        git: &GitInstallation,
        programs: Programs,
    ) -> impl Iterator<Item = Variable> {
        let reachable: Vec<Variable> = match programs {
            Programs::Unreachable => vec![
                ("PATH".into(), Self::nowhere(git).to_owned()),
                ("GIT_EXEC_PATH".into(), Self::nowhere(git).to_owned()),
            ],
            Programs::Filters => vec![("PATH".into(), git.path().to_owned())],
        };
        READ_VARIABLES
            .iter()
            .map(|(name, value)| (Cow::from(*name), OsString::from(value)))
            .chain(reachable)
            .chain(self.no_network())
    }

    /// Un clone parziale scarica da solo gli oggetti mancanti: così non lo fa.
    pub fn no_network(&self) -> [Variable; 2] {
        // Le versioni meno recenti di git ignorano la prima. E se git è avviato da uno script che
        // ricostruisce il PATH, ogni protocollo resta comunque vietato tranne uno, dal nome casuale. Con un
        // nome fisso, o vuoto, il repository potrebbe definirne uno che si chiama così.
        let only_protocol = OsString::from(&*self.only_protocol);
        [
            ("GIT_NO_LAZY_FETCH".into(), "1".into()),
            ("GIT_ALLOW_PROTOCOL".into(), only_protocol),
        ]
    }
}

impl super::Git {
    /// Un posto in cui non si trova nessun programma.
    pub(crate) fn nowhere(&self) -> &OsStr {
        Protections::nowhere(&self.installation)
    }
}

/// Nome diverso a ogni avvio, che chi prepara un repository non può conoscere.
pub fn unpredictable_name() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}
