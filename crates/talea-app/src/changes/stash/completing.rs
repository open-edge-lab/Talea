//! Che cosa si fa dopo che git ha rimesso uno stash. Può rispondere che è andata bene anche se manca qualcosa.

use std::collections::BTreeSet;

use talea_core::{CommitId, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{LeftOut, read_status, write_left_out};

use super::applying::versions_in;
use super::making_way::Cleared;
use crate::changes::ChangeTurn;
use crate::changes::local_work::LocalWork;

/// Uno stash appena rimesso, anche se restano dei conflitti da risolvere.
pub struct JustApplied<'a> {
    pub turn: &'a ChangeTurn,
    pub stash: CommitId,
    /// Nomi dei suoi file.
    pub incoming: &'a BTreeSet<String>,
    /// Quelli che gli hanno fatto posto.
    pub cleared: &'a Cleared,
    /// Com'era la cartella prima.
    pub before: Option<&'a LocalWork>,
    /// Vero se con uno sparse checkout qualche file può essere rimasto fuori dal disco.
    pub is_sparse: bool,
}

impl JustApplied<'_> {
    /// Scrive ciò che git ha lasciato fuori dal disco, e poi controlla. Restituisce i nomi dei file che non sono tornati
    /// come dovevano: allora chi chiama rimette tutto com'era. `after` è lo stato di adesso, e resta aggiornato.
    pub async fn complete(
        &self,
        after: &mut WorkTreeStatus,
    ) -> Result<Vec<String>, OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        if self.is_sparse {
            let open = after.conflicted.iter().map(|it| it.path.as_str()).collect();
            let left_out = write_left_out(git, layout, self.stash, self.incoming, &open).await;
            if !matches!(left_out, Ok(LeftOut::Nothing)) {
                *after = read_status(git.reader(), layout).await?;
            }
            if let LeftOut::Clashing(files) = left_out? {
                return Ok(files);
            }
        }
        let gone = self.cleared.not_back(self.turn, self.stash, after).await;
        if gone.is_empty() {
            self.put_exact_back().await;
        }
        Ok(gone)
    }

    /// Filtri e fine riga possono aver cambiato i byte: dove non si è unito nulla tornano quelli di prima.
    async fn put_exact_back(&self) {
        let versions = versions_in(self.stash);
        if let Some(work) = self.turn.repository().exact_copies().of(self.stash) {
            let is_free = |path: &RepositoryPath| !self.cleared.is_present(path);
            work.put_exact_back(self.turn, &versions, is_free).await;
        }
        if let Some(before) = self.before {
            // Quelli di chi c'era già sono più recenti.
            let is_present = |path: &RepositoryPath| self.cleared.is_present(path);
            before
                .put_exact_back(self.turn, &versions, is_present)
                .await;
        }
    }
}
