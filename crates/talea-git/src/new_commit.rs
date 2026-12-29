//! Creazione di un commit.

use talea_core::{CommitMessage, RepositoryLayout};
use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::merging_by_line::merging_autostash_by_line;
use crate::paused::read_autostashes;
use crate::runner::{Answer, ChangingGit};
use crate::text::without_terminal_codes;

const COMMAND: &str = "commit";

/// Il messaggio arriva così com'è scritto: anche una riga che comincia con `#` ne fa parte.
const ARGUMENTS: &[&str] = &["--file=-", "--cleanup=whitespace"];

/// Com'è andato un commit che git ha preso in carico.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitAnswer {
    Created,
    /// Un hook lo ha rifiutato. Ciò che ha scritto di solito spiega perché.
    Refused {
        output: String,
    },
    NothingStaged,
}

/// Registra ciò che è in stage. Si può fermare: finché un hook lavora non è ancora cambiato nulla.
pub async fn create_commit(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    message: &CommitMessage,
    interruption: &CancellationToken,
) -> Result<CommitAnswer, GitError> {
    commit(git, repository, &[], message, interruption).await
}

/// Sostituisce l'ultimo commit, aggiungendovi ciò che è in stage. Autore e data restano gli stessi.
pub async fn amend_commit(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    message: &CommitMessage,
    interruption: &CancellationToken,
) -> Result<CommitAnswer, GitError> {
    commit(git, repository, &["--amend"], message, interruption).await
}

async fn commit(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    options: &[&str],
    message: &CommitMessage,
    interruption: &CancellationToken,
) -> Result<CommitAnswer, GitError> {
    if git.sources().is_some() {
        // Alla fine git li rimette nella cartella, anche se non c'è nessuna operazione in pausa.
        let autostashes = read_autostashes(git.reader(), repository).await;
        git.beware_of(repository, &autostashes).await?;
    }
    let by_line = merging_autostash_by_line(git.reader(), repository).await?;
    let arguments = ARGUMENTS.iter().chain(options);
    let answer = git
        .change(repository, COMMAND, arguments)
        .with_settings(&by_line)
        .leaving_nested_alone()
        .about(message.as_str().as_bytes().to_vec())
        .interruptible(interruption)
        .answer()
        .await?;
    explain(answer)
}

/// Con il codice 1 git può voler dire che non c'è nulla da registrare, o che un hook ha rifiutato. Nel
/// primo caso lo scrive nella risposta, dove un hook non può scrivere.
fn explain(answer: Answer) -> Result<CommitAnswer, GitError> {
    match answer.exit_code {
        Some(0) => Ok(CommitAnswer::Created),
        Some(1) if answer.has_nothing_to_commit() => Ok(CommitAnswer::NothingStaged),
        Some(1) => Ok(CommitAnswer::Refused {
            output: without_terminal_codes(&answer.stderr),
        }),
        // Mentre lavorava un hook il branch è andato avanti: ne ha creato uno qualcun altro.
        _ if answer.stderr.contains("cannot lock ref 'HEAD'") => Err(GitError::Outdated {
            reason: answer.stderr,
        }),
        _ => Err(answer.into_author_failure(COMMAND)),
    }
}
