//! Ripensarci dopo aver scartato qualcosa, o quando lo scarto non è riuscito.

use talea_core::{OperationError, RepositoryPath};

use super::Discard;
use crate::changes::unregistered::keep_what_is_not_back;
use crate::changes::work_return::WorkReturn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

impl Discard<'_> {
    /// Rimette i file scartati, fra quelli indicati, dopo un errore. Resta com'è adesso ciò che intanto l'utente ha
    /// scritto o registrato: la versione scartata allora va nel cestino. Restituisce l'errore da dare all'utente.
    pub async fn put_back(
        &self,
        stopped: OperationError,
        is_touched: impl Fn(&RepositoryPath) -> bool,
    ) -> OperationError {
        let Some(before) = &self.before else {
            return stopped;
        };
        if let Err(error) = before.undo_clearing(self.turn, &is_touched).await {
            tracing::error!(%error, "the discarded changes could not be put back");
        }
        keep_what_is_not_back(self.turn, before, is_touched, &self.new, stopped).await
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
