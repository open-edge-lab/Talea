//! Risposta di un comando che modifica un repository.

use crate::error::{GitError, is_about_a_file};
use crate::process::{ProcessOutput, USUAL_OUTPUT_BYTES};
use crate::text::without_passwords;

/// Com'è andata, anche quando git ha rifiutato.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) exit_code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: String,
}

impl From<ProcessOutput> for Answer {
    fn from(output: ProcessOutput) -> Self {
        Self {
            exit_code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        }
    }
}

impl Answer {
    /// Tutto ciò che hanno scritto git e i programmi che ha avviato, senza le password degli indirizzi: un hook conosce
    /// quello a cui si sta inviando. Di un elenco lungissimo solo la fine.
    pub(crate) fn everything_said(&self) -> String {
        let end = usize::try_from(USUAL_OUTPUT_BYTES).unwrap_or(usize::MAX);
        let stdout = &self.stdout[self.stdout.len().saturating_sub(end)..];
        let stdout = String::from_utf8_lossy(stdout);
        let parts = [stdout.trim_end(), &self.stderr];
        let parts = parts.into_iter().filter(|part| !part.is_empty());
        without_passwords(&parts.collect::<Vec<_>>().join("\n"))
    }

    /// Vero se lo ha scritto git. Le righe del server, che può scriverci qualsiasi cosa, cominciano con `remote: `.
    pub(crate) fn git_says(&self, text: &str) -> bool {
        let mut lines = self.stderr.lines();
        lines.any(|line| !line.starts_with("remote:") && line.contains(text))
    }

    /// Riferimenti che git ha scritto scaricando, o a cui ha provato, come `origin/main`. Servono solo a confrontarli:
    /// i nomi li sceglie il server.
    pub(crate) fn names_written(&self) -> Vec<&str> {
        let lines = self
            .stderr
            .lines()
            .filter(|line| !line.starts_with("remote:"));
        let written = lines.filter_map(|line| line.split_once(" -> "));
        // In un nome non può esserci uno spazio: ciò che segue lo aggiunge git.
        let names = written.filter_map(|(_, after)| after.split_whitespace().next());
        names.collect()
    }

    /// Vero se un branch o un tag con quel nome esiste già, o se ne esiste uno che lo impedisce: `a` e
    /// `a/b` non possono stare insieme.
    pub(crate) fn is_name_taken(&self) -> bool {
        let is_refused = self.exit_code != Some(0);
        is_refused
            && (self.stderr.contains("already exists") || self.stderr.contains("cannot create"))
    }

    /// Vero se può mancare l'inizio di ciò che ha scritto git: se ne conserva solo la fine.
    pub(crate) fn has_lost_lines(&self) -> bool {
        let most = usize::try_from(USUAL_OUTPUT_BYTES).unwrap_or(usize::MAX);
        // Per leggerlo come testo se n'è già tolto qualche spazio.
        self.stderr.len() > most / 2
    }

    /// Vero se il sistema non ha lasciato sostituire un file di lavoro, anche se git ha proseguito.
    pub(crate) fn has_failed_on_a_file(&self) -> bool {
        is_about_a_file(&self.stderr)
    }

    /// Vero se un altro programma stava usando lo stage.
    pub(crate) fn is_about_a_busy_stage(&self) -> bool {
        let is_locked = self.stderr.contains("index.lock': File exists");
        is_locked || self.stderr.contains("Unable to write index")
    }

    /// Vero se git non sa con quale nome ed email firmare.
    pub(crate) fn is_about_the_author(&self) -> bool {
        self.stderr.contains("tell me who you are") || self.stderr.contains("empty ident name")
    }

    /// Fallimento di un comando che registra anche chi lo ha eseguito.
    pub(crate) fn into_author_failure(self, command: &str) -> GitError {
        if self.is_about_the_author() {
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
