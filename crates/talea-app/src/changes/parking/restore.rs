//! Ritorno delle modifiche messe da parte, quando l'operazione è riuscita.

use talea_core::{OperationError, WorkTreeStatus};
use talea_git::{Rewrite, read_status};

use super::Parked;
use crate::changes::ChangeTurn;
use crate::changes::stash::{Applied, apply_on_top};
use crate::changes::work_return::WorkReturn;
use crate::undo::Inverse;

/// Com'è andato il ritorno delle modifiche.
#[derive(Debug)]
pub struct Restored {
    /// Come rimettere le modifiche di prima, dopo aver annullato l'operazione.
    pub actions: Vec<Inverse>,
    /// Vero se le modifiche sono rimaste nello stash.
    pub is_work_stashed: bool,
}

impl Parked {
    /// L'operazione è riuscita: le modifiche tornano sopra al suo risultato. Se non ci stanno restano nello
    /// stash, e la cartella rimane com'è.
    pub async fn restore(self, turn: &ChangeTurn) -> Result<Restored, OperationError> {
        if self.is_taken_back(turn).await? {
            return Ok(Restored {
                actions: Vec::new(),
                is_work_stashed: false,
            });
        }
        let status = read_status(turn.git().reader(), turn.layout()).await?;
        if let Some(applied) = self.apply(turn, &status).await? {
            let actions = match &self.work {
                // Tornando indietro si riscrive la copia esatta, al posto di ciò che ne è derivato.
                Some(work) => {
                    let also = applied.also_changed;
                    let back = WorkReturn::after_git(turn, work.clone(), also).await?;
                    vec![Inverse::RestoreWork(Box::new(back))]
                }
                None => Vec::new(),
            };
            self.forget(turn).await;
            return Ok(Restored {
                actions,
                is_work_stashed: false,
            });
        }
        let mut actions = Vec::new();
        // Se durante la pausa l'utente ha modificato gli stessi file, tornando indietro li perderebbe: allora
        // si annulla solo l'operazione.
        if let Some(work) = &self.work
            && self.is_free(turn, &status).await?
        {
            let back = WorkReturn::prepare(turn, work.clone(), None).await?;
            actions.push(Inverse::RestoreWork(Box::new(back)));
            actions.push(Inverse::DropStash { stash: self.stash });
        }
        if let Some(note) = &self.note {
            // Chi ha chiesto l'operazione saprà che le modifiche sono rimaste lì.
            note.remove(turn.layout());
        }
        Ok(Restored {
            actions,
            is_work_stashed: true,
        })
    }

    /// Applica lo stash alla cartella, che è come dice `status`. Se non riesce del tutto rimette ogni cosa
    /// com'era, e non restituisce nulla.
    pub(super) async fn apply(
        &self,
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
    ) -> Result<Option<Applied>, OperationError> {
        if !turn.is_still_trusted().await {
            // Per scrivere i file partirebbero programmi che l'utente non ha visto. Li vedrà quando
            // riprenderà le modifiche dallo stash.
            return Ok(None);
        }
        let applied = apply_on_top(turn, status, self.stash).await?;
        match &applied.outcome {
            Ok(Rewrite::Done) if applied.is_whole => return Ok(Some(applied)),
            outcome => tracing::info!(?outcome, "the local changes stay in a stash"),
        }
        applied.take_away(turn).await?;
        Ok(None)
    }
}
