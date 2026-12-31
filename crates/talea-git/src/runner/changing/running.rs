//! Avvio di un comando che modifica un repository: con quali protezioni, e che cosa resta da pulire se non riesce.

use std::ffi::OsString;
use std::time::{Duration, Instant, SystemTime};

use super::{Change, InLog};
use crate::error::GitError;
use crate::filters::disable_filters;
use crate::nested::ignore_nested;
#[cfg(feature = "faults")]
use crate::process::ProcessError;
use crate::process::{
    Bond, Companion, Console, ProcessLimits, ProcessRequest, USUAL_OUTPUT_BYTES, run_change,
};
use crate::runner::Starting;
use crate::runner::answer::Answer;
use crate::runner::change_settings::{OPTIONS, VARIABLES, WITHOUT_MAINTENANCE, can_be_silenced};
use crate::runner::invocation::{ConfigOverride, location_if_needed, override_variables};
use crate::runner::locks::{
    PATIENCE, network_locks, possible_locks, remove_lock_left_behind, wait_until_free,
};
use crate::runner::network::{self, Network};
use crate::runner::protections::{Protections, REPOSITORY_VARIABLES};

/// Un hook può impiegare molto, e chi aspetta può fermarlo: il limite serve solo per quelli dimenticati.
const LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_hours(1),
    stdout_bytes: USUAL_OUTPUT_BYTES,
};

impl<'a> Change<'a> {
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
        // Intanto può averla presa qualcun altro.
        if let Some(lock) = &self.awaited {
            wait_until_free(lock, PATIENCE).await?;
        }
        let interruption = self.interruption.clone();
        let in_log = self.in_log;
        // Mentre si parla con un altro computer l'utente può cominciare un commit: la sua prenotazione non si tocca.
        let is_beside_others = network.is_some() && self.awaited.is_none();
        #[cfg(feature = "faults")]
        let is_answer_lost = crate::faults::before_command(crate::faults::Step::Changing, command)
            .map_err(|error| crate::faults::failure_of(command, error))?;
        let running = git.log.start(Starting {
            folder: repository.root(),
            command,
            arguments: &self.arguments,
            input: match &self.gate {
                Some(gate) if self.input.is_empty() => &gate.preamble,
                _ => &self.input,
            },
            is_change: true,
        });
        let request = self.request(runs_hooks, &overrides);
        let progress = network.map(Network::progress);
        // In un'allocazione a sé: è grande, come per le letture.
        let finished = Box::pin(run_change(request, &interruption, progress)).await;
        #[cfg(feature = "faults")]
        let finished = finished.and_then(|output| {
            let lost = || ProcessError::Communication(std::io::ErrorKind::BrokenPipe.into());
            (!is_answer_lost).then_some(output).ok_or_else(lost)
        });
        let output = match finished {
            Ok(output) => output,
            Err(error) => {
                running.failed(&error);
                let mut locks = Vec::new();
                if network.is_some() {
                    locks.extend(network_locks(repository));
                }
                if !is_beside_others {
                    locks.extend(possible_locks(repository));
                }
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
        let said = match in_log {
            InLog::Everything => answer.everything_said(),
            InLog::WithoutAnswer => String::new(),
        };
        running.exited(answer.exit_code, &said);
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
        overrides.extend(self.network.into_iter().flat_map(Network::accounts));
        overrides.extend(self.settings.iter().cloned());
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
            limits: ProcessLimits {
                stdout_bytes: self.output_bytes,
                ..network.map_or(LIMITS, |_| network::LIMITS)
            },
            console: Console::Hidden,
            bond: Bond::Loose,
            input: self.input,
            gate: self.gate,
            companion: self.strategy.map(|strategy| strategy as &dyn Companion),
        }
    }
}
