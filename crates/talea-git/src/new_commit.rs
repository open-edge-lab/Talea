//! Creazione di un commit.

use talea_core::{CommitMessage, RepositoryLayout};
use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::runner::{Answer, ChangingGit};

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
    let arguments = ARGUMENTS.iter().chain(options);
    let answer = git
        .change(repository, COMMAND, arguments)
        .about(message.as_str().as_bytes().to_vec())
        .interruptible(interruption)
        .answer()
        .await?;
    explain(answer)
}

/// Con il codice 1 git può voler dire che non c'è nulla da registrare, o che un hook ha rifiutato. Nel
/// primo caso lo scrive nella risposta, dove un hook non può scrivere.
fn explain(answer: Answer) -> Result<CommitAnswer, GitError> {
    let said = String::from_utf8_lossy(&answer.stdout);
    let says = |text: &str| said.contains(text);
    match answer.exit_code {
        Some(0) => Ok(CommitAnswer::Created),
        Some(1)
            if says("nothing to commit") || says("nothing added") || says("no changes added") =>
        {
            Ok(CommitAnswer::NothingStaged)
        }
        Some(1) => Ok(CommitAnswer::Refused {
            output: without_terminal_codes(&answer.stderr),
        }),
        _ if is_identity_unknown(&answer.stderr) => Err(GitError::IdentityUnknown),
        _ if answer.stderr.contains("failed to sign") => Err(GitError::SigningFailed {
            reason: answer.stderr,
        }),
        _ => Err(answer.into_failure(COMMAND)),
    }
}

/// Molti programmi colorano ciò che scrivono anche se nessun terminale li ascolta.
fn without_terminal_codes(text: &str) -> String {
    const ESCAPE: char = '\u{1b}';
    const BELL: char = '\u{7}';
    let mut plain = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != ESCAPE {
            plain.push(character);
            continue;
        }
        match characters.next() {
            // Colori e movimenti del cursore finiscono con una lettera.
            Some('[') => drop(characters.find(|end| ('@'..='~').contains(end))),
            // Collegamenti e titoli della finestra: `ESC \\` si chiude al giro successivo.
            Some(']') => drop(characters.find(|end| matches!(*end, BELL | ESCAPE))),
            _ => {}
        }
    }
    plain
}

fn is_identity_unknown(stderr: &str) -> bool {
    stderr.contains("tell me who you are") || stderr.contains("empty ident name")
}

#[cfg(test)]
mod tests {
    use super::without_terminal_codes;

    #[test]
    fn colors_are_removed_and_text_is_kept() {
        let colored = "\u{1b}[31;1m✖ 2 errors\u{1b}[0m in [src]\u{1b}[K\n\u{1b}[?25hdone";
        assert_eq!(without_terminal_codes(colored), "✖ 2 errors in [src]\ndone");
        let titled = "a\u{1b}]0;title\u{7}b\u{1b}(Bc";
        assert_eq!(without_terminal_codes(titled), "abBc");
        assert_eq!(without_terminal_codes("cut \u{1b}[3"), "cut ");
    }
}
