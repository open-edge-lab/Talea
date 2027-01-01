//! Un conflitto risolto con un testo composto dall'utente.

use talea_core::{ConflictVersion, RepositoryLayout, Resolution};

use crate::conflict_change::ConflictChange;
use crate::conflict_parts::{Versions, Written, encode};
use crate::conflict_state::ConflictState;
use crate::conflicts::is_merged_by_line;
use crate::error::GitError;
use crate::hashing::store_content;
use crate::registered::Registered;
use crate::runner::ChangingGit;

/// Ciò che l'utente vuole al posto di un conflitto.
#[derive(Debug, Clone, Copy)]
pub struct ComposedText<'a> {
    pub text: &'a str,
    /// Che cosa aveva davanti mentre lo componeva.
    pub version: &'a ConflictVersion,
}

impl ConflictChange {
    /// Risolve un conflitto con questo testo, se versioni, file e operazione sono ancora quelli visti. Il file si legge
    /// adesso: `seen` di [`Self::apply`] deve essere di prima.
    pub async fn composing(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        state: ConflictState,
        composed: ComposedText<'_>,
    ) -> Result<Self, GitError> {
        let path = state.path();
        let outdated = |reason: String| GitError::Outdated { reason };
        let conflict = state.versions(git.reader(), repository).await?;
        if Written::read(repository, path)?.version_with(&state, &conflict) != *composed.version {
            return Err(outdated(format!("{path} has changed in the meantime")));
        }
        let is_merged = is_merged_by_line(git.reader(), repository, path);
        let versions = Versions::read(git.reader(), repository, &conflict, is_merged).await?;
        let versions = versions
            .map_err(|reason| outdated(format!("{path} cannot be joined by line: {reason:?}")))?;
        let content = encode(composed.text, versions.encoding);
        let content = content.ok_or_else(|| GitError::CharacterNotAllowed {
            path: path.to_string(),
        })?;
        let object = store_content(git.reader(), repository, content).await?;
        let mode = versions.mode;
        let settled = conflict.settled_with(&Registered { mode, object });
        let choice = (settled, Resolution::Edited);
        Self::settling(git, repository, state, conflict, choice).await
    }
}
