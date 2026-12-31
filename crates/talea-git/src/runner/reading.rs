//! Lettura da avviare, con ciò che la distingue dalle altre.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use talea_core::{CommitId, RepositoryLayout};

use super::Git;
use super::invocation::{Invocation, Programs, READ_LIMITS, STREAMING_LIMITS, override_variables};
use crate::error::GitError;
use crate::filters::disable_filters;
use crate::process::ProcessLimits;

/// Su Windows un comando non può superare i 32.767 caratteri.
const MOST_NAMES: usize = 100;

/// Comando che non modifica il repository.
///
/// Senza altre indicazioni non riceve dati, non apre i file di lavoro e deve rispondere in fretta. Se
/// chi aspetta rinuncia, git viene chiuso.
#[derive(Debug)]
#[must_use]
pub struct Reading<'a> {
    pub(super) git: &'a Git,
    pub(super) repository: &'a RepositoryLayout,
    pub(super) invocation: Invocation<'a>,
    pub(super) opens_work_files: bool,
}

impl Reading<'_> {
    /// Consegna dei dati al comando, per esempio un elenco troppo lungo per gli argomenti. Anche la
    /// risposta può allora essere lunga.
    pub(crate) fn about(mut self, input: Vec<u8>) -> Self {
        self.invocation.input = input;
        self.invocation.limits = STREAMING_LIMITS;
        self
    }

    /// Anche se riceve dei dati, deve rispondere in fretta.
    pub(crate) fn quickly(mut self) -> Self {
        self.invocation.limits = READ_LIMITS;
        self
    }

    /// Solo sui file indicati, se i nomi stanno in un comando: chi chiama cerca comunque i suoi nella risposta. Vanno
    /// in fondo, dopo `--`.
    pub(crate) fn among(mut self, names: &[&str]) -> Self {
        if names.len() <= MOST_NAMES {
            let names = names.iter().map(OsString::from);
            self.invocation.arguments.extend(names);
        }
        self
    }

    /// Guarda uno stage a parte, invece di quello del repository.
    pub(crate) fn with_stage(mut self, stage: &Path) -> Self {
        let variable = ("GIT_INDEX_FILE".into(), stage.as_os_str().to_owned());
        self.invocation.variables.push(variable);
        self
    }

    /// Per i comandi che confrontano il contenuto dei file di lavoro.
    pub fn of_work_files(mut self) -> Self {
        self.opens_work_files = true;
        self
    }

    /// Per i comandi che guardano dentro un commit: i nomi che contiene non vengono mai cercati sul
    /// disco.
    pub(crate) fn of_commit(mut self, commit: CommitId) -> Self {
        self.invocation.ignore_disk(commit);
        self
    }

    /// Legge gli oggetti come sono. Altrimenti il repository può farne trovare altri al loro posto (`git
    /// replace`), e un file tornerebbe con un contenuto diverso.
    pub(crate) fn of_real_objects(mut self) -> Self {
        let variable = ("GIT_NO_REPLACE_OBJECTS".into(), "1".into());
        self.invocation.variables.push(variable);
        self
    }

    /// Rinuncia se la risposta supera `largest_bytes`.
    pub(crate) fn up_to(mut self, largest_bytes: u64) -> Self {
        self.invocation.limits.stdout_bytes = largest_bytes;
        self
    }

    /// Per un file di cui non si sa quanto è grande, o che un filtro deve prima scaricare.
    pub(crate) fn of_any_size(mut self) -> Self {
        self.invocation.limits = ProcessLimits {
            time: Duration::from_hours(1),
            stdout_bytes: u64::MAX,
        };
        self
    }

    /// Rinuncia se non risponde entro `limit`.
    pub(crate) fn within(mut self, limit: Duration) -> Self {
        self.invocation.limits.time = limit;
        self
    }

    /// Risposta intera.
    pub async fn output(self) -> Result<Vec<u8>, GitError> {
        let mut output = Vec::new();
        self.stream(|part| output.extend_from_slice(part)).await?;
        Ok(output)
    }

    /// Risposta intera e codice di uscita, per i comandi che con quel numero non dicono solo se sono riusciti.
    pub(crate) async fn answer(self) -> Result<(Option<i32>, Vec<u8>), GitError> {
        let mut output = Vec::new();
        match self.stream(|part| output.extend_from_slice(part)).await {
            Ok(()) => Ok((Some(0), output)),
            Err(GitError::Failed { exit_code, .. }) => Ok((exit_code, output)),
            Err(error) => Err(error),
        }
    }

    /// Risposta a pezzi, mentre arriva.
    pub(crate) async fn stream(mut self, receive: impl FnMut(&[u8])) -> Result<(), GitError> {
        if self.opens_work_files {
            if self.git.runs_filters() {
                self.git.look_again(self.repository).await;
            }
            if self.git.runs_filters() {
                self.invocation.programs = Programs::Filters;
            } else {
                // Anche questa è una lettura, che quindi contiene un'altra lettura.
                let overrides = Box::pin(disable_filters(self.git, self.repository)).await?;
                let variables = override_variables(&overrides);
                self.invocation.variables.extend(variables);
            }
        }
        self.git.run(self.invocation, receive).await
    }
}
