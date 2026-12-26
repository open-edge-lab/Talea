//! Comandi che modificano un repository.

use std::ffi::OsString;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use talea_core::RepositoryLayout;
use tokio_util::sync::CancellationToken;

use super::answer::Answer;
use super::change_settings::{OPTIONS, VARIABLES};
use super::invocation::{ConfigOverride, Variable, location_variables, override_variables};
use super::locks::{index_lock, possible_locks, remove_lock_left_behind, wait_until_free};
use super::protections::{Protections, REPOSITORY_VARIABLES};
use super::{ChangingGit, Git};
use crate::error::GitError;
use crate::filters::disable_filters;
use crate::nested::ignore_nested;
use crate::process::{Bond, Console, ProcessLimits, ProcessRequest, run_change};
use crate::work_file::is_link;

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
}

impl Change<'_> {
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
            ..
        } = self;
        let lock = index_lock(repository);
        wait_until_free(&lock).await?;
        git.look_again(repository).await;
        let started = Instant::now();
        let started_at = SystemTime::now();
        let runs_hooks = self.runs_hooks && git.runs_hooks();
        let no_hooks = (!runs_hooks).then(|| Protections::no_hooks(&git.installation));
        let mut overrides = Vec::new();
        if !runs_hooks {
            overrides.extend(git.without_configured_hooks());
        }
        let runs_filters = git.runs_filters();
        if !runs_filters && !can_be_silenced(command, &self.arguments) {
            return Err(GitError::SettingsWouldChange);
        }
        if !runs_filters {
            overrides.extend(disable_filters(git, repository).await?);
            overrides.push(ConfigOverride {
                key: "core.fsmonitor".to_owned(),
                value: "false",
            });
        }
        let no_network = (!runs_filters).then(|| git.protections.no_network());
        if !self.looks_into_nested {
            overrides.extend(ignore_nested(git, repository).await?);
        }
        if !(self.follows_folders && git.follows_folders()) {
            overrides.push(ConfigOverride {
                key: "merge.directoryRenames".to_owned(),
                value: "false",
            });
        }
        let request = ProcessRequest {
            program: git.installation.executable(),
            arguments: OPTIONS
                .iter()
                .map(OsString::from)
                .chain(no_hooks.into_iter().flatten())
                .chain([command.into()])
                .chain(self.arguments)
                .collect(),
            directory: Some(repository.root()),
            set_variables: VARIABLES
                .iter()
                .map(|(name, value)| ((*name).into(), OsString::from(value)))
                .chain([("PATH".into(), git.installation.path().to_owned())])
                .chain(location_if_needed(repository))
                .chain(git.installation.variables())
                .chain(no_network.into_iter().flatten())
                .chain(self.variables)
                .chain(override_variables(&overrides))
                .collect(),
            removed_variables: REPOSITORY_VARIABLES,
            limits: LIMITS,
            console: Console::Hidden,
            bond: Bond::Loose,
            input: self.input,
        };
        // In un'allocazione a sé: è grande, come per le letture.
        let finished = Box::pin(run_change(request, &self.interruption)).await;
        let output = finished.map_err(|error| {
            for lock in possible_locks(repository) {
                remove_lock_left_behind(&lock, started_at);
            }
            GitError::from_process(command, error)
        })?;
        tracing::debug!(
            command,
            exit_code = output.status.code(),
            elapsed_ms = started.elapsed().as_millis(),
            "git changed the repository"
        );
        Ok(Answer {
            exit_code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }
}

/// Vero per i comandi che non possono avviare altro che hook, filtri e `core.fsmonitor`, tutti programmi che
/// si riescono a spegnere. Gli altri possono firmare, o unire due versioni di un file con un programma scelto
/// dal repository: con delle impostazioni che l'utente non ha approvato non partono.
fn can_be_silenced(command: &str, arguments: &[OsString]) -> bool {
    let first = arguments.first().and_then(|argument| argument.to_str());
    match command {
        "add" | "branch" | "commit-tree" | "config" | "hash-object" | "read-tree" | "reset"
        | "restore" | "symbolic-ref" | "update-index" | "update-ref" | "write-tree" => true,
        "am" | "cherry-pick" | "merge" | "rebase" | "revert" => first == Some("--quit"),
        "stash" => matches!(first, Some("drop" | "store")),
        "worktree" => first == Some("remove"),
        _ => false,
    }
}

/// Di solito git trova da sé le cartelle, come dal terminale. Indicargliele sarebbe più prudente, ma le
/// erediterebbero gli hook, e i comandi di git che lanciano in altri repository sbaglierebbero posto.
fn location_if_needed(repository: &RepositoryLayout) -> Vec<Variable> {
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
