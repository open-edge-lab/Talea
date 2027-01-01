//! Ciò che si trova nella cartella al posto di un file in conflitto.

use std::io::Read;

use talea_core::{ConflictVersion, RepositoryLayout, RepositoryPath};

use super::versions::Versions;
use crate::conflict_state::ConflictState;
use crate::difference::{LARGEST_BYTES, version_of};
use crate::error::GitError;
use crate::hand_written::is_shown_by_git;
use crate::runner::Git;
use crate::shown_versions::{ShownVersions, unended_lines};
use crate::staged_file::StagedFile;
use crate::stamps::read_stamp;
use crate::work_file::WorkFile;

pub enum Written {
    Missing,
    File(Vec<u8>),
    /// Un collegamento, una cartella o un file enorme: non si confronta con nulla. Dice com'è adesso.
    Other(String),
}

impl Written {
    pub fn read(repository: &RepositoryLayout, path: &RepositoryPath) -> Result<Self, GitError> {
        let found = WorkFile::find(repository.root(), path);
        let file = repository.root().join(path.as_str());
        if found == WorkFile::Missing {
            return Ok(Self::Missing);
        }
        if matches!(found, WorkFile::File { .. }) {
            let failure = |error| GitError::file(&file, error);
            let mut content = Vec::new();
            // Con i segni di git può essere lungo come le versioni messe insieme.
            let most = LARGEST_BYTES * 4;
            let reader = std::fs::File::open(&file).map_err(failure)?;
            reader
                .take(most + 1)
                .read_to_end(&mut content)
                .map_err(failure)?;
            if content.len() as u64 <= most {
                return Ok(Self::File(content));
            }
        }
        Ok(Self::Other(format!("{found:?} {:?}", read_stamp(&file))))
    }

    /// Vero se mostra insieme questi due testi, e niente altro: basta leggerlo. Se no può averli scritti git in un altro
    /// modo, e lo dice [`Self::shows_both`].
    pub fn shows_only(&self, ours: &[u8], theirs: &[u8]) -> bool {
        let Self::File(content) = self else {
            return false;
        };
        ShownVersions::read(content).is_some_and(|shown| shown.are(ours, theirs))
    }

    /// Vero se mostra insieme le due versioni, come le ha scritte git.
    pub async fn shows_both(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        versions: &Versions,
    ) -> Result<bool, GitError> {
        match self {
            Self::File(content) => {
                is_shown_by_git(git, repository, versions.in_order(), content).await
            }
            Self::Missing | Self::Other(_) => Ok(false),
        }
    }

    pub fn is_one_of(&self, versions: &Versions) -> bool {
        let is_missing = matches!(self, Self::Missing);
        is_missing
            || versions
                .in_order()
                .iter()
                .any(|version| self.is_like(version))
    }

    /// Vero se ha le stesse righe: nella cartella può andare a capo in un altro modo.
    pub fn is_like(&self, content: &[u8]) -> bool {
        matches!(self, Self::File(written) if unended_lines(written).eq(unended_lines(content)))
    }

    /// Riconosce tutto ciò che si è visto: cambia se cambia una versione o il file, se il conflitto viene risolto e se
    /// l'operazione va avanti.
    pub fn version_with(&self, state: &ConflictState, conflict: &StagedFile) -> ConflictVersion {
        let mut seen = format!("{state:?} {conflict:?}").into_bytes();
        match self {
            Self::Missing => seen.push(0),
            Self::File(content) => {
                seen.push(1);
                seen.extend(content);
            }
            Self::Other(description) => {
                seen.push(2);
                seen.extend(description.bytes());
            }
        }
        ConflictVersion(version_of(&seen).0)
    }
}
