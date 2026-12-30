//! Comandi che parlano con un altro computer: si vede a che punto sono, e si possono fermare.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use talea_core::Transfer;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::invocation::{ConfigOverride, Variable};
use crate::error::GitError;
use crate::known_references::KnownReferences;
use crate::process::{ProcessLimits, USUAL_OUTPUT_BYTES};
use crate::remote_names::RemoteNames;

/// Un repository enorme su una rete lenta può impiegare ore, e chi aspetta può fermarlo.
pub const LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_hours(24),
    stdout_bytes: USUAL_OUTPUT_BYTES,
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
    // Altrimenti git può abbreviare i nomi di ciò che scrive.
    "-c",
    "fetch.output=full",
];

/// Un collegamento con un altro computer.
#[derive(Debug, Clone)]
pub struct Network {
    interruption: CancellationToken,
    progress: watch::Sender<Option<Transfer>>,
    questions: Questions,
    /// Ciò che si conosceva prima di collegarsi.
    known: KnownReferences,
    names: Arc<RemoteNames>,
}

/// Chi risponde quando git, o ssh, chiede un nome, una password o una conferma. Prima cercano da sé: nel portachiavi, o
/// nell'agente di ssh.
#[derive(Debug, Clone)]
pub enum Questions {
    /// Nessuno: chi non viene riconosciuto non insiste, e non apre finestre. Vale per ciò che parte da solo.
    Unanswered {
        /// Comando con cui ssh lo sa, da [`crate::read_silent_ssh`].
        ssh: Option<OsString>,
        /// Può conoscere già l'account che serve a git.
        assistant: Option<Assistant>,
    },
    AskedBy(Assistant),
}

/// Programma a cui git e ssh si rivolgono. Le variabili gli dicono a chi portare la domanda.
///
/// A git risponde come un portachiavi: riceve protocollo, server e nome già separati, senza doverli ricavare da una
/// frase. Di ssh conosce solo la frase, che può averla scritta l'altro computer.
#[derive(Debug, Clone)]
pub struct Assistant {
    pub program: PathBuf,
    pub variables: Vec<(&'static str, OsString)>,
    /// Indirizzi dei server per cui conosce già un account, come `https://example.com/gitlab`. Lì git si rivolge solo a
    /// lui: l'account che ha funzionato lo consegnerebbe a ogni portachiavi, e in qualcuno resterebbe scritto in
    /// chiaro. Fra due che valgono per lo stesso indirizzo conta l'ultimo.
    pub known_servers: Vec<String>,
}

impl Assistant {
    /// Primo argomento con cui lo avvia git. L'ultimo è `get`, `store` o `erase`. In mezzo, dove git si rivolge solo a
    /// lui, c'è il posto del server fra quelli conosciuti.
    pub const FOR_GIT: &str = "git-credential";

    /// Per i server conosciuti è l'unico portachiavi. Per gli altri è l'ultimo: git lo interroga se nessuno sa
    /// rispondere.
    fn as_keychain(&self) -> Vec<ConfigOverride> {
        // Per avviarlo git passa da una shell, dove un percorso può contenere spazi.
        let Some(program) = self.program.to_str() else {
            tracing::warn!("git cannot start a program with such a path");
            return Vec::new();
        };
        let program = if cfg!(windows) {
            program.replace('\\', "/")
        } else {
            program.to_owned()
        };
        let program = program.replace('\'', r"'\''");
        let last = ConfigOverride {
            key: "credential.helper".to_owned(),
            value: format!("!'{program}' {}", Self::FOR_GIT).into(),
        };
        let servers = self.known_servers.iter().enumerate();
        let alone = servers.flat_map(|(number, server)| {
            let key = format!("credential.{server}.helper");
            // Uno vuoto cancella tutti quelli scritti prima.
            [
                String::new(),
                format!("!'{program}' {} {number}", Self::FOR_GIT),
            ]
            .map(|value| ConfigOverride {
                key: key.clone(),
                value: value.into(),
            })
        });
        [last].into_iter().chain(alone).collect()
    }
}

impl Network {
    /// Per un lavoro lungo che non passa dalla rete: chi aspetta può fermare anche quello.
    pub(crate) fn stop_if_interrupted(&self, command: &str) -> Result<(), GitError> {
        if self.interruption.is_cancelled() {
            let command = command.to_owned();
            return Err(GitError::Interrupted { command });
        }
        Ok(())
    }

    pub fn new(
        interruption: CancellationToken,
        progress: watch::Sender<Option<Transfer>>,
        questions: Questions,
    ) -> Self {
        Self {
            interruption,
            progress,
            questions,
            known: KnownReferences::default(),
            names: Arc::default(),
        }
    }

    /// `known` lo dice [`crate::check_kept_apart`]. `names` dura quanto il repository.
    #[must_use]
    pub fn knowing(self, known: KnownReferences, names: Arc<RemoteNames>) -> Self {
        Self {
            known,
            names,
            ..self
        }
    }

    pub(crate) fn known(&self) -> &KnownReferences {
        &self.known
    }

    pub(crate) fn names(&self) -> &RemoteNames {
        &self.names
    }

    pub fn interruption(&self) -> &CancellationToken {
        &self.interruption
    }

    pub(crate) fn progress(&self) -> &watch::Sender<Option<Transfer>> {
        &self.progress
    }

    fn assistant(&self) -> Option<&Assistant> {
        match &self.questions {
            Questions::Unanswered { assistant, .. } => assistant.as_ref(),
            Questions::AskedBy(assistant) => Some(assistant),
        }
    }

    /// Impostazioni con cui git chiede gli account all'assistente.
    pub(super) fn accounts(&self) -> Vec<ConfigOverride> {
        self.assistant()
            .map(Assistant::as_keychain)
            .unwrap_or_default()
    }

    pub(super) fn variables(&self) -> Vec<Variable> {
        let given = self.assistant().into_iter();
        let given = given.flat_map(|assistant| assistant.variables.clone());
        let mut variables: Vec<Variable> = given
            .map(|(name, value)| (name.into(), value))
            .chain([
                // Vuota, e non assente: git non deve usare il programma che risponde a ssh, né uno scelto dal
                // repository.
                ("GIT_ASKPASS".into(), OsString::new()),
                // Con questa ssh non cerca un terminale, dove nessuno potrebbe rispondere.
                ("SSH_ASKPASS_REQUIRE".into(), "force".into()),
            ])
            .collect();
        // Le versioni che non la conoscono vogliono sapere almeno che c'è uno schermo.
        if std::env::var_os("DISPLAY").is_none_or(|display| display.is_empty()) {
            variables.push(("DISPLAY".into(), "talea".into()));
        }
        match &self.questions {
            Questions::Unanswered { ssh, .. } => {
                variables.push(("GCM_INTERACTIVE".into(), "never".into()));
                variables.push(("SSH_ASKPASS".into(), OsString::new()));
                let ssh = ssh.iter();
                variables.extend(ssh.map(|ssh| ("GIT_SSH_COMMAND".into(), ssh.clone())));
            }
            Questions::AskedBy(assistant) => {
                let program = assistant.program.clone().into_os_string();
                variables.push(("SSH_ASKPASS".into(), program));
            }
        }
        variables
    }
}

#[cfg(test)]
mod tests {
    use super::Assistant;

    #[test]
    fn the_shell_reads_the_path_as_one_word() {
        let command = |program: &str| {
            let assistant = Assistant {
                program: program.into(),
                variables: Vec::new(),
                known_servers: vec!["https://a.b/c".to_owned()],
            };
            let settings = assistant.as_keychain();
            let settings = settings
                .iter()
                .map(|it| (it.key.as_str(), it.value.as_ref()));
            let [("credential.helper", all), alone @ ..] = &settings.collect::<Vec<_>>()[..] else {
                panic!("the first one is for every address");
            };
            let key = "credential.https://a.b/c.helper";
            assert_eq!(alone, [(key, ""), (key, format!("{all} 0").as_str())]);
            (*all).to_owned()
        };
        let expected = "!'/opt/it'\\''s here/talea' git-credential";
        assert_eq!(command("/opt/it's here/talea"), expected);
        if cfg!(windows) {
            let expected = "!'C:/Program Files/Talea/talea.exe' git-credential";
            assert_eq!(command("C:\\Program Files\\Talea\\talea.exe"), expected);
        }
    }
}
