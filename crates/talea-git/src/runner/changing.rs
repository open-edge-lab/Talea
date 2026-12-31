//! Comandi che modificano un repository.

mod guarded;
mod running;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;
use tokio_util::sync::CancellationToken;

pub(crate) use self::guarded::{Reservation, change_entries};

use super::invocation::{ConfigOverride, Variable};
use super::locks::index_lock;
use super::network::Network;
use super::{ChangingGit, Git};
use crate::foreseen_merge::Strategy;
use crate::process::{Gate, USUAL_OUTPUT_BYTES};

/// Vedi [`Change::keeping_output`].
pub(crate) const LONGEST_LIST_BYTES: u64 = 64 * 1024 * 1024;

impl ChangingGit {
    pub(crate) fn change<'a, I>(
        &'a self,
        repository: &'a RepositoryLayout,
        command: &'static str,
        arguments: I,
    ) -> Change<'a>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        Change {
            git: &self.git,
            repository,
            command,
            arguments: arguments.into_iter().map(Into::into).collect(),
            variables: Vec::new(),
            settings: Vec::new(),
            input: Vec::new(),
            gate: None,
            interruption: CancellationToken::new(),
            runs_hooks: true,
            looks_into_nested: true,
            follows_folders: false,
            awaited: Some(index_lock(repository)),
            strategy: None,
            network: None,
            output_bytes: USUAL_OUTPUT_BYTES,
            in_log: InLog::Everything,
        }
    }
}

/// Comando da eseguire. Una volta partito va fino in fondo, anche se nessuno lo aspetta più.
#[derive(Debug)]
#[must_use]
pub(crate) struct Change<'a> {
    git: &'a Git,
    repository: &'a RepositoryLayout,
    command: &'static str,
    arguments: Vec<OsString>,
    variables: Vec<Variable>,
    settings: Vec<ConfigOverride>,
    input: Vec<u8>,
    /// Vedi [`change_entries`] e [`Change::run_if`].
    gate: Option<Gate>,
    interruption: CancellationToken,
    runs_hooks: bool,
    looks_into_nested: bool,
    follows_folders: bool,
    /// Prenotazione di un altro programma, che si aspetta prima di cominciare.
    awaited: Option<PathBuf>,
    strategy: Option<&'a Strategy>,
    /// Manca per i comandi che restano su questo computer.
    network: Option<&'a Network>,
    /// Quanto si conserva di ciò che scrive.
    output_bytes: u64,
    in_log: InLog,
}

/// Che cosa racconta di un comando il log che vede l'utente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InLog {
    Everything,
    /// Non ciò che ha scritto.
    WithoutAnswer,
}

impl<'a> Change<'a> {
    /// Per i comandi che parlano con un altro computer. Non toccano né lo stage né i file: intanto si può lavorare.
    pub(crate) fn over(mut self, network: &'a Network) -> Self {
        self.interruption = network.interruption().clone();
        self.network = Some(network);
        self.awaited = None;
        self
    }

    /// Per l'unico comando in rete che scrive anche lo stage e i file, quando nessun altro li sta ancora usando.
    pub(crate) fn writing_files(mut self) -> Self {
        self.awaited = Some(index_lock(self.repository));
        self
    }

    /// Per un elenco, che serve intero. Di uno ancora più lungo resta solo la fine: chi lo legge deve rifiutarlo.
    pub(crate) fn keeping_output(mut self) -> Self {
        self.output_bytes = LONGEST_LIST_BYTES;
        self
    }

    /// Per i comandi che rispondono con una password: il log non dice che cosa hanno scritto.
    pub(crate) fn in_secret(mut self) -> Self {
        self.in_log = InLog::WithoutAnswer;
        self
    }

    /// Chi non sa rispondere da sé rinuncia: nessuna finestra, e nessuna domanda.
    pub(crate) fn asking_nobody(mut self) -> Self {
        let silent = [
            ("GCM_INTERACTIVE", "never"),
            ("GIT_ASKPASS", ""),
            ("SSH_ASKPASS", ""),
        ];
        let silent = silent.map(|(name, value)| (name.into(), value.into()));
        self.variables.extend(silent);
        self
    }

    /// Consegna dei dati al comando.
    pub(crate) fn about(mut self, input: Vec<u8>) -> Self {
        self.input = input;
        self
    }

    /// Limita il comando ai file indicati. I nomi valgono alla lettera: `*` e `:` non hanno un
    /// significato speciale.
    pub(crate) fn on_files<'p>(mut self, paths: impl IntoIterator<Item = &'p str>) -> Self {
        let paths: Vec<_> = paths.into_iter().collect();
        self.input = paths.join("\0").into_bytes();
        let options = ["--pathspec-from-file=-", "--pathspec-file-nul"];
        self.arguments.extend(options.map(OsString::from));
        self.variables
            .push(("GIT_LITERAL_PATHSPECS".into(), "1".into()));
        self
    }

    /// Come descrivere il cambiamento nella storia dei movimenti del branch (`git reflog`).
    pub(crate) fn recorded_as(mut self, action: String) -> Self {
        self.variables
            .push(("GIT_REFLOG_ACTION".into(), action.into()));
        self
    }

    /// Non avvia gli hook: né quelli che l'utente non ha visto, né per un passo intermedio di cui non
    /// saprebbero che cosa pensare.
    pub(crate) fn without_hooks(mut self) -> Self {
        self.runs_hooks = false;
        self
    }

    /// Per i comandi che confrontano la cartella con l'ultimo commit, o ne descrivono lo stato: non guardano
    /// dentro i repository che si trovano in questo.
    pub(crate) fn leaving_nested_alone(mut self) -> Self {
        self.looks_into_nested = false;
        self
    }

    /// Per le unioni: possono seguire le cartelle rinominate, se è stato controllato.
    pub(crate) fn following_folders(mut self) -> Self {
        self.follows_folders = true;
        self
    }

    /// Fa trovare a git il programma che applica un'unione già calcolata.
    pub(crate) fn with_strategy(mut self, strategy: &'a Strategy) -> Self {
        let mut folders = self.git.installation.path().to_owned();
        folders.push(if cfg!(windows) { ";" } else { ":" });
        folders.push(strategy.folder());
        self.strategy = Some(strategy);
        self.variables.push(("PATH".into(), folders));
        let variables = strategy.variables().iter();
        self.variables
            .extend(variables.map(|(name, value)| ((*name).into(), value.clone())));
        self
    }

    /// Per questo comando prevale su ciò che dice il repository.
    pub(crate) fn with_setting(mut self, key: &str, value: String) -> Self {
        let (key, value) = (key.to_owned(), value.into());
        self.settings.push(ConfigOverride { key, value });
        self
    }

    /// Come [`Self::with_setting`], per più di una.
    pub(crate) fn with_settings(mut self, settings: &[ConfigOverride]) -> Self {
        self.settings.extend_from_slice(settings);
        self
    }

    /// Non legge e non scrive lo stage: può partire anche se un altro programma lo sta usando.
    pub(crate) fn without_stage(mut self) -> Self {
        self.awaited = None;
        self
    }

    /// Lavora su uno stage a parte. Quello del repository non cambia.
    pub(crate) fn with_stage(mut self, stage: &Path) -> Self {
        self.variables
            .push(("GIT_INDEX_FILE".into(), stage.as_os_str().to_owned()));
        self
    }

    /// Lascia firmare git al posto dell'utente, come fa `git stash` se non conosce nome ed email.
    pub(crate) fn signed_by_git(mut self) -> Self {
        for role in ["AUTHOR", "COMMITTER"] {
            let variables = [("NAME", "git stash"), ("EMAIL", "git@stash")];
            self.variables.extend(
                variables.map(|(name, value)| (format!("GIT_{role}_{name}").into(), value.into())),
            );
        }
        self
    }

    /// Permette di fermare il comando. Solo per quelli che, fermati a metà, non lasciano tracce.
    pub(crate) fn interruptible(mut self, interruption: &CancellationToken) -> Self {
        self.interruption = interruption.clone();
        self
    }
}
