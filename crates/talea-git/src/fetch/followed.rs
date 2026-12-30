//! Scaricare il branch che se ne segue uno, e sapere con certezza a che commit si trova.

use talea_core::{AnyBranch, RepositoryLayout};

use super::download::Download;
use super::places::Arrived;
use crate::error::GitError;
use crate::following::Followed;
use crate::remote_names::Learned;
use crate::runner::{ChangingGit, Network};
use crate::work_file::IS_CASE_IGNORED;

/// Scarica solo quello: tutto il resto può aspettare, chi ha chiesto un pull no. Niente se nel remoto non c'è.
pub async fn fetch_followed(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    followed: &Followed,
    network: &Network,
) -> Result<Option<Arrived>, GitError> {
    let download = Download {
        git,
        repository,
        remote,
        network,
    };
    if let Some(name) = followed.branch_name() {
        download.make_sure_of(name).await?;
    }
    let here = match &followed.tracking {
        AnyBranch::Remote { name, .. } | AnyBranch::Local { name } => name.as_str(),
    };
    let arrived = download.fetch_one(&followed.reference, here).await?;
    if arrived.is_none()
        // L'utente deve vedere che non c'è più, e che cosa c'è al suo posto.
        && let Err(error) = download.fetch_all().await
    {
        tracing::warn!(%error, "the other branches of the remote were not updated");
    }
    Ok(arrived)
}

impl Download<'_> {
    /// Si rifiuta se quel nome può venire da come il disco scrive una cartella: nel remoto potrebbe averlo preso un
    /// altro, apposta. Quasi sempre lo si sa già, e non serve chiedere nulla.
    async fn make_sure_of(&self, name: &str) -> Result<(), GitError> {
        if !IS_CASE_IGNORED {
            return Ok(());
        }
        let known = || {
            let learned = self.network.names().of(self.repository, self.remote);
            learned.unwrap_or_default()
        };
        let is_sure = |learned: &Learned| !name.contains('/') || learned.is_sure_of(name);
        let learned = known();
        if is_sure(&learned) && !learned.is_confused(name) {
            return Ok(());
        }
        self.fetch_all().await?;
        if known().is_confused(name) {
            let name = name.to_owned();
            return Err(GitError::BranchesConfused { name });
        }
        Ok(())
    }
}
