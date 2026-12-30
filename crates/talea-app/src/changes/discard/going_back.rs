//! Ripensarci dopo aver scartato qualcosa, o quando lo scarto non è riuscito.

use std::collections::BTreeSet;

use talea_core::{OperationError, RepositoryPath};

use super::Discard;
use crate::changes::unregistered::keep_what_is_not_back;
use crate::changes::work_return::WorkReturn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

impl Discard<'_> {
    /// Rimette i file scartati, fra quelli indicati, dopo un errore. Restituisce quello da dare all'utente.
    pub(super) async fn put_back(
        &self,
        stopped: OperationError,
        is_touched: impl Fn(&RepositoryPath) -> bool,
    ) -> OperationError {
        self.put_back_except(stopped, &BTreeSet::new(), is_touched)
            .await
    }

    /// Come [`Self::put_back`]. Resta com'è adesso ciò che l'utente ha scritto nel frattempo, e i file `newer`, che ha
    /// cambiato un commit arrivato intanto: di quelli la versione scartata va nel cestino.
    pub async fn put_back_except(
        &self,
        stopped: OperationError,
        newer: &BTreeSet<String>,
        is_touched: impl Fn(&RepositoryPath) -> bool,
    ) -> OperationError {
        let Some(before) = &self.before else {
            return stopped;
        };
        let returns = |path: &RepositoryPath| is_touched(path) && !newer.contains(path.as_str());
        if let Err(error) = before.undo_clearing(self.turn, returns).await {
            tracing::error!(%error, "the discarded changes could not be put back");
        }
        // I file nuovi nel cestino ci sono già.
        let was_taken = |path: &RepositoryPath| is_touched(path) && !self.new.contains(path);
        keep_what_is_not_back(self.turn, before, was_taken, stopped).await
    }

    /// Come rimettere ciò che è stato scartato. Niente se erano solo file nuovi troppo grandi.
    pub async fn way_back(&self) -> Result<Option<Inverse>, OperationError> {
        let Some(before) = self.before.clone() else {
            return Ok(None);
        };
        let back = WorkReturn::after_git(self.turn, before, None).await?;
        Ok(Some(Inverse::RestoreWork(Box::new(back))))
    }

    /// Rende annullabile lo scarto.
    pub(super) async fn finish(self) -> Result<(), OperationError> {
        let back = match self.way_back().await {
            Ok(back) => back,
            Err(error) => return Err(self.put_back(error, |_| true).await),
        };
        let label = UndoLabel::Discard {
            files: self.files.iter().count(),
        };
        match back {
            Some(back) => self.turn.journal().record(UndoStep::new(label, vec![back])),
            None => {
                tracing::info!(
                    "the new files are too large to be copied: they are only in the trash"
                );
            }
        }
        Ok(())
    }
}
