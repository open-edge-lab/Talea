//! Editor che l'utente ha scelto in git.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::Git;

/// Comando indicato dall'utente nella sua configurazione. Quello indicato dal repository non conta: lo
/// sceglierebbe chi lo ha scritto.
pub async fn read_editor(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<String>, GitError> {
    let arguments = ["--show-scope", "-z", "--get-all", "core.editor"];
    let output = match git.reading(repository, "config", arguments).output().await {
        // È la risposta prevista quando l'impostazione non esiste.
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => return Ok(None),
        output => output?,
    };
    // Per ogni valore da dove viene, uno zero, il valore e uno zero. Vale l'ultimo.
    let output = String::from_utf8_lossy(&output);
    let mut fields = output.split_terminator('\0');
    let mut editor = None;
    while let (Some(scope), Some(value)) = (fields.next(), fields.next()) {
        if matches!(scope, "system" | "global") {
            editor = Some(value.to_owned());
        }
    }
    Ok(editor.filter(|editor| !editor.trim().is_empty()))
}
