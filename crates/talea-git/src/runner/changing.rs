//! Comandi che modificano un repository.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use talea_core::RepositoryLayout;
use tokio_util::sync::CancellationToken;

use super::Git;
use super::invocation::{Variable, location_variables};
use super::protections::REPOSITORY_VARIABLES;
use crate::error::{GitError, is_about_a_file};
use crate::process::{Bond, Console, ProcessLimits, ProcessRequest, run_change};

/// Un hook può impiegare molto, e chi aspetta può fermarlo: il limite serve solo per quelli dimenticati.
const LIMITS: ProcessLimits = ProcessLimits {
    time: Duration::from_hours(1),
    stdout_bytes: u64::MAX,
};

/// Attesa che un altro programma finisca di usare il repository: di solito bastano pochi millisecondi.
const PATIENCE: Duration = Duration::from_secs(3);
const NEXT_LOOK: Duration = Duration::from_millis(50);

const OPTIONS: &[&str] = &[
    "--no-pager",
    "-c",
    "color.ui=false",
    // La manutenzione può durare minuti: non deve ritardare un commit.
    "-c",
    "gc.auto=0",
    "-c",
    "maintenance.auto=false",
    // Meglio chiedere nome ed email che ricavarli dal nome del PC.
    "-c",
    "user.useConfigOnly=true",
];

const VARIABLES: &[(&str, &str)] = &[
    // I messaggi vengono riconosciuti dal testo, quindi servono in inglese. Il resto della lingua non
    // cambia, perché la ricevono anche gli hook.
    ("LANGUAGE", "en"),
    ("GIT_TERMINAL_PROMPT", "0"),
    // Un comando che non fa nulla e riesce: i messaggi proposti da git vanno bene come sono.
    ("GIT_EDITOR", ":"),
    ("GIT_SEQUENCE_EDITOR", ":"),
];

/// Git con cui si può modificare un repository: hook, filtri e firme lavorano come dal terminale.
#[derive(Debug, Clone)]
pub struct ChangingGit(Git);

impl Git {
    /// Copia con cui modificare i repository: i programmi che indicano possono partire.
    ///
    /// Solo per i repository che non ne hanno, o di cui l'utente ha detto di fidarsi.
    pub fn for_changes(&self) -> ChangingGit {
        ChangingGit(self.running_filters())
    }
}

impl ChangingGit {
    /// Per le letture che accompagnano una modifica: restano protette come tutte le altre.
    pub fn reader(&self) -> &Git {
        &self.0
    }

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
}

/// Com'è andata, anche quando git ha rifiutato.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) exit_code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: String,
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
        let started = Instant::now();
        let started_at = SystemTime::now();
        let request = ProcessRequest {
            program: git.installation.executable(),
            arguments: OPTIONS
                .iter()
                .map(OsString::from)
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
                .chain(self.variables)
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
            remove_lock_left_behind(&lock, started_at);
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

impl Answer {
    /// Vero se un branch o un tag con quel nome esiste già, o se ne esiste uno che lo impedisce: `a` e
    /// `a/b` non possono stare insieme.
    pub(crate) fn is_name_taken(&self) -> bool {
        let is_refused = self.exit_code != Some(0);
        is_refused
            && (self.stderr.contains("already exists") || self.stderr.contains("cannot create"))
    }

    /// Vero se il sistema non ha lasciato sostituire un file di lavoro, anche se git ha proseguito.
    pub(crate) fn has_failed_on_a_file(&self) -> bool {
        is_about_a_file(&self.stderr)
    }

    /// Fallimento di un comando che registra anche chi lo ha eseguito.
    pub(crate) fn into_author_failure(self, command: &str) -> GitError {
        if self.stderr.contains("tell me who you are") || self.stderr.contains("empty ident name") {
            GitError::IdentityUnknown
        } else if self.stderr.contains("unmerged files") {
            GitError::ConflictsLeft
        } else if self.stderr.contains("failed to sign") || self.stderr.contains("unable to sign") {
            GitError::SigningFailed {
                reason: self.stderr,
            }
        } else {
            self.into_failure(command)
        }
    }

    pub(crate) fn into_failure(self, command: &str) -> GitError {
        let Self {
            exit_code, stderr, ..
        } = self;
        GitError::Failed {
            command: command.to_owned(),
            exit_code,
            stderr,
        }
    }
}

/// Di solito git trova da sé le cartelle, come dal terminale. Indicargliele sarebbe più prudente, ma le
/// erediterebbero gli hook, e i comandi di git che lanciano in altri repository sbaglierebbero posto.
fn location_if_needed(repository: &RepositoryLayout) -> Vec<Variable> {
    let is_found = repository
        .work_tree()
        .is_some_and(|work_tree| work_tree.join(".git").symlink_metadata().is_ok());
    if is_found {
        Vec::new()
    } else {
        location_variables(repository)
    }
}

/// File con cui git prenota una modifica allo stage.
fn index_lock(repository: &RepositoryLayout) -> PathBuf {
    repository.git_dir().join("index.lock")
}

async fn wait_until_free(lock: &Path) -> Result<(), GitError> {
    let give_up = Instant::now() + PATIENCE;
    while lock.symlink_metadata().is_ok() {
        if Instant::now() > give_up {
            let lock = lock.to_owned();
            return Err(GitError::Busy { lock });
        }
        tokio::time::sleep(NEXT_LOOK).await;
    }
    Ok(())
}

/// Un git chiuso di forza non riesce a togliere la propria prenotazione, e il repository resterebbe
/// bloccato. Quella di un altro programma, più vecchia, non si tocca.
fn remove_lock_left_behind(lock: &Path, started_at: SystemTime) {
    let created = lock.symlink_metadata().and_then(|lock| lock.modified());
    if created.is_ok_and(|created| created >= started_at)
        && let Err(error) = std::fs::remove_file(lock)
    {
        tracing::warn!(%error, "the lock of an interrupted change was not removed");
    }
}
