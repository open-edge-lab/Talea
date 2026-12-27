//! Comandi che modificano un repository.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use talea_core::RepositoryLayout;
use tokio_util::sync::CancellationToken;

use super::answer::Answer;
use super::change_settings::{OPTIONS, VARIABLES, WITHOUT_MAINTENANCE, can_be_silenced};
use super::invocation::{ConfigOverride, Variable, location_if_needed, override_variables};
use super::locks::{
    PATIENCE, index_lock, network_locks, possible_locks, remove_lock_left_behind, wait_until_free,
};
use super::network::{self, Network};
use super::protections::{Protections, REPOSITORY_VARIABLES};
use super::{ChangingGit, Git, Starting};
use crate::error::GitError;
use crate::filters::disable_filters;
use crate::foreseen_merge::Strategy;
use crate::nested::ignore_nested;
use crate::process::{Bond, Companion, Console, ProcessLimits, ProcessRequest, run_change};

/// Un hook può impiegare molto, e chi aspetta può fermarlo: il limite serve solo per quelli dimenticati.
const LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_hours(1),
    stdout_bytes: u64::MAX,
};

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
            git: &self.0,
            repository,
            command,
            arguments: arguments.into_iter().map(Into::into).collect(),
            variables: Vec::new(),
            input: Vec::new(),
            interruption: CancellationToken::new(),
            runs_hooks: true,
            looks_into_nested: true,
            follows_folders: false,
            awaited: Some(index_lock(repository)),
            strategy: None,
            network: None,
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
    input: Vec<u8>,
    interruption: CancellationToken,
    runs_hooks: bool,
    looks_into_nested: bool,
    follows_folders: bool,
    /// Prenotazione di un altro programma, che si aspetta prima di cominciare.
    awaited: Option<PathBuf>,
    strategy: Option<&'a Strategy>,
    /// Manca per i comandi che restano su questo computer.
    network: Option<&'a Network>,
}

impl<'a> Change<'a> {
    /// Per i comandi che parlano con un altro computer. Non toccano né lo stage né i file: intanto si può lavorare.
    pub(crate) fn over(mut self, network: &'a Network) -> Self {
        self.interruption = network.interruption().clone();
        self.network = Some(network);
        self.awaited = None;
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

    /// Esegue il comando, che deve riuscire.
    pub(crate) async fn run(self) -> Result<Vec<u8>, GitError> {
        let command = self.command;
        let answer = self.answer().await?;
        if answer.exit_code == Some(0) {
            Ok(answer.stdout)
        } else {
            Err(answer.into_failure(command))
        }
    }

    /// Esegue il comando e ne riporta la risposta, qualunque sia.
    pub(crate) async fn answer(self) -> Result<Answer, GitError> {
        let Self {
            git,
            repository,
            command,
            network,
            ..
        } = self;
        if let Some(lock) = &self.awaited {
            wait_until_free(lock, PATIENCE).await?;
        }
        git.look_again(repository).await;
        let started = Instant::now();
        let started_at = SystemTime::now();
        let runs_hooks = self.runs_hooks && git.runs_hooks();
        let overrides = self.overrides(runs_hooks).await?;
        let interruption = self.interruption.clone();
        let running = git.log.start(Starting {
            folder: repository.root(),
            command,
            arguments: &self.arguments,
            input: &self.input,
            is_change: true,
        });
        let request = self.request(runs_hooks, &overrides);
        let progress = network.map(Network::progress);
        // In un'allocazione a sé: è grande, come per le letture.
        let finished = Box::pin(run_change(request, &interruption, progress)).await;
        let output = match finished {
            Ok(output) => output,
            Err(error) => {
                running.failed(&error);
                let locks = match network {
                    // Intanto l'utente può aver cominciato un commit: la sua prenotazione non si tocca.
                    Some(_) => network_locks(repository),
                    None => possible_locks(repository),
                };
                for lock in locks {
                    remove_lock_left_behind(&lock, started_at);
                }
                return Err(GitError::from_process(command, error));
            }
        };
        tracing::debug!(
            command,
            exit_code = output.status.code(),
            elapsed_ms = started.elapsed().as_millis(),
            "git changed the repository"
        );
        let answer = Answer::from(output);
        running.exited(answer.exit_code, &answer.everything_said());
        Ok(answer)
    }

    /// Impostazioni che per questo comando prevalgono su quelle del repository.
    async fn overrides(&self, runs_hooks: bool) -> Result<Vec<ConfigOverride>, GitError> {
        let (git, repository) = (self.git, self.repository);
        let mut overrides = Vec::new();
        if !runs_hooks {
            overrides.extend(git.without_configured_hooks());
        }
        if !git.runs_filters() {
            if !can_be_silenced(self.command, &self.arguments) {
                return Err(GitError::SettingsWouldChange);
            }
            overrides.extend(disable_filters(git, repository).await?);
            overrides.push(ConfigOverride {
                key: "core.fsmonitor".to_owned(),
                value: "false".into(),
            });
        }
        if !self.looks_into_nested {
            overrides.extend(ignore_nested(git, repository).await?);
        }
        if !(self.follows_folders && git.follows_folders()) {
            overrides.push(ConfigOverride {
                key: "merge.directoryRenames".to_owned(),
                value: "false".into(),
            });
        }
        overrides.extend(self.network.and_then(Network::accounts));
        Ok(overrides)
    }

    fn request(self, runs_hooks: bool, overrides: &[ConfigOverride]) -> ProcessRequest<'a> {
        let (git, network) = (self.git, self.network);
        let no_hooks = (!runs_hooks).then(|| Protections::no_hooks(&git.installation));
        let no_network = (!git.runs_filters()).then(|| git.protections.no_network());
        let is_ordinary = self.command != "maintenance";
        ProcessRequest {
            program: git.installation.executable(),
            arguments: OPTIONS
                .iter()
                .chain(WITHOUT_MAINTENANCE.iter().filter(|_| is_ordinary))
                .chain(network.iter().flat_map(|_| network::OPTIONS))
                .map(OsString::from)
                .chain(no_hooks.into_iter().flatten())
                .chain([self.command.into()])
                .chain(self.arguments)
                .collect(),
            directory: Some(self.repository.root()),
            set_variables: VARIABLES
                .iter()
                .map(|(name, value)| ((*name).into(), OsString::from(value)))
                .chain([("PATH".into(), git.installation.path().to_owned())])
                .chain(location_if_needed(self.repository))
                .chain(git.installation.variables())
                .chain(no_network.into_iter().flatten())
                .chain(network.into_iter().flat_map(Network::variables))
                .chain(self.variables)
                .chain(override_variables(overrides))
                .collect(),
            removed_variables: REPOSITORY_VARIABLES,
            limits: network.map_or(LIMITS, |_| network::LIMITS),
            console: Console::Hidden,
            bond: Bond::Loose,
            input: self.input,
            companion: self.strategy.map(|strategy| strategy as &dyn Companion),
        }
    }
}
