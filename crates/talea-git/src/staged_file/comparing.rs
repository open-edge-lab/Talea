//! Confronti fra ciò che lo stage contiene in momenti diversi.

use talea_core::{CommitId, RepositoryLayout, RepositoryPath};

use super::{SETTLED, StagedFiles};
use crate::error::GitError;
use crate::registered::read_registered;
use crate::runner::Git;

impl StagedFiles {
    /// Vero se di un file contengono la stessa cosa.
    pub fn is_same_for(&self, path: &RepositoryPath, other: &Self) -> bool {
        self.0.get(path) == other.0.get(path)
    }

    /// Solo le voci diverse da ciò che registra un commit.
    pub async fn changed_since(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        commit: CommitId,
    ) -> Result<Self, GitError> {
        let names: Vec<_> = self.0.keys().map(RepositoryPath::as_str).collect();
        let registered = read_registered(git, repository, &commit.to_string(), &names).await?;
        let is_changed = |path: &&RepositoryPath| {
            let entries = self.0.get(*path).map_or(&[][..], Vec::as_slice);
            match (entries, registered.get(path.as_str())) {
                ([], None) => false,
                ([entry], Some(known)) => {
                    entry.version != SETTLED
                        || entry.object != known.object
                        || entry.mode != known.mode
                }
                _ => true,
            }
        };
        Ok(self.only(self.0.keys().filter(is_changed)))
    }

    /// File che non sono come in nessuno dei due momenti.
    pub fn unlike(&self, one: &Self, other: &Self) -> Vec<RepositoryPath> {
        let files = self.0.keys();
        let unlike = files.filter(|path| {
            let mut moments = [one, other].into_iter();
            !moments.any(|moment| self.is_same_for(path, moment))
        });
        unlike.cloned().collect()
    }
}
