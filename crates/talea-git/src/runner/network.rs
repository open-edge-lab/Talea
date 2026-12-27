//! Comandi che parlano con un altro computer: si vede a che punto sono, e si possono fermare.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use talea_core::Transfer;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::invocation::Variable;
use crate::process::ProcessLimits;

/// Un repository enorme su una rete lenta può impiegare ore, e chi aspetta può fermarlo.
pub const LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_hours(24),
    stdout_bytes: u64::MAX,
};

/// Impostazioni di ogni comando in rete.
pub const OPTIONS: &[&str] = &[
    // Un server che tace per due minuti non risponderà più. Mentre prepara i dati git lo sente ogni 5 secondi.
    "-c",
    "http.lowSpeedLimit=1",
    "-c",
    "http.lowSpeedTime=120",
    // Se gli oggetti sono pochi git li riceve in un altro modo, che non dice a che punto è.
    "-c",
    "fetch.unpackLimit=1",
    // Un repository dentro al repository ha remoti e programmi suoi.
    "-c",
    "fetch.recurseSubmodules=false",
    "-c",
    "push.recurseSubmodules=no",
];

/// Un collegamento con un altro computer.
#[derive(Debug, Clone)]
pub struct Network {
    interruption: CancellationToken,
    progress: watch::Sender<Option<Transfer>>,
    questions: Questions,
}

/// Chi risponde quando git, o ssh, chiede un nome, una password o una conferma. Prima cerca da sé: nel portachiavi,
/// o nell'agente di ssh.
#[derive(Debug, Clone)]
pub enum Questions {
    /// Nessuno: chi non viene riconosciuto non insiste, e non apre finestre. Vale per ciò che parte da solo.
    Unanswered {
        /// Comando con cui ssh lo sa, da [`crate::read_silent_ssh`].
        ssh: Option<OsString>,
    },
    /// Un programma, che riceve la domanda e scrive la risposta. Le variabili gli dicono a chi chiederla.
    AskedBy {
        program: PathBuf,
        variables: Vec<(&'static str, OsString)>,
    },
}

impl Network {
    pub fn new(
        interruption: CancellationToken,
        progress: watch::Sender<Option<Transfer>>,
        questions: Questions,
    ) -> Self {
        Self {
            interruption,
            progress,
            questions,
        }
    }

    pub fn interruption(&self) -> &CancellationToken {
        &self.interruption
    }

    pub(crate) fn progress(&self) -> &watch::Sender<Option<Transfer>> {
        &self.progress
    }

    pub(super) fn variables(&self) -> Vec<Variable> {
        // Con questa ssh non cerca un terminale, dove nessuno potrebbe rispondere.
        let no_terminal = ("SSH_ASKPASS_REQUIRE".into(), "force".into());
        // Le versioni che non la conoscono vogliono sapere almeno che c'è uno schermo.
        let has_screen = std::env::var_os("DISPLAY").is_some_and(|display| !display.is_empty());
        let screen = (!has_screen).then(|| ("DISPLAY".into(), "talea".into()));
        let answers: Vec<Variable> = match &self.questions {
            Questions::Unanswered { ssh } => {
                let silent = [
                    ("GCM_INTERACTIVE".into(), "never".into()),
                    ("GIT_ASKPASS".into(), OsString::new()),
                    ("SSH_ASKPASS".into(), OsString::new()),
                ];
                let ssh = ssh
                    .iter()
                    .map(|ssh| ("GIT_SSH_COMMAND".into(), ssh.clone()));
                silent.into_iter().chain(ssh).collect()
            }
            Questions::AskedBy { program, variables } => {
                let asked = ["GIT_ASKPASS", "SSH_ASKPASS"];
                let asked = asked.map(|name| (name.into(), program.clone().into_os_string()));
                let variables = variables.iter();
                let variables = variables.map(|(name, value)| ((*name).into(), value.clone()));
                asked.into_iter().chain(variables).collect()
            }
        };
        answers
            .into_iter()
            .chain([no_terminal])
            .chain(screen)
            .collect()
    }
}
