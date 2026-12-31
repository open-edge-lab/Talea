//! Un conflitto risolto con un testo composto dall'utente.

use talea_core::{ConflictVersion, RepositoryLayout, RepositoryPath, Resolution};

use crate::conflict_parts::{Versions, Written, encode};
use crate::conflicts::{put_in_place, remember};
use crate::error::GitError;
use crate::hashing::store_content;
use crate::registered::Registered;
use crate::runner::ChangingGit;
use crate::staged_file::StagedFile;
use crate::stamps::Stamps;

/// Ciò che l'utente vuole al posto di un conflitto.
#[derive(Debug, Clone, Copy)]
pub struct ComposedText<'a> {
    pub text: &'a str,
    /// Che cosa aveva davanti mentre lo componeva.
    pub version: &'a ConflictVersion,
}

/// Risolve un conflitto con questo testo, se versioni e file sono ancora quelli visti. `seen` è di prima che del file
/// si facesse una copia.
pub async fn write_composed(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
    composed: ComposedText<'_>,
    seen: &Stamps,
) -> Result<(), GitError> {
    let conflict = StagedFile::read_conflict(git.reader(), repository, path).await?;
    let outdated = |reason: String| GitError::Outdated { reason };
    if Written::read(repository, path)?.version_with(&conflict) != *composed.version {
        return Err(outdated(format!("{path} has changed in the meantime")));
    }
    let versions = Versions::read(git.reader(), repository, &conflict).await?;
    let versions = versions
        .map_err(|reason| outdated(format!("{path} cannot be joined by line: {reason:?}")))?;
    let content = encode(composed.text, versions.encoding);
    let content = content.ok_or_else(|| GitError::CharacterNotAllowed {
        path: path.to_string(),
    })?;
    let object = store_content(git.reader(), repository, content).await?;
    let mode = versions.mode;
    let settled = conflict.settled_with(&Registered { mode, object });
    put_in_place(git, repository, &settled, seen).await?;
    remember(repository, &conflict, Resolution::Edited, &settled);
    Ok(())
}
