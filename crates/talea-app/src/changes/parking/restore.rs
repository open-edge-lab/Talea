//! Ritorno delle modifiche messe da parte, quando l'operazione è riuscita.

use talea_core::{ChosenFiles, CommitId, OperationError, WorkTreeStatus};
use talea_git::{Rewrite, read_status, settle_stash};

use super::Parked;
use crate::changes::ChangeTurn;
use crate::changes::local_work::LocalWork;
use crate::changes::stash::{Applied, apply_on_top};
use crate::changes::work_return::WorkReturn;
use crate::undo::Inverse;

/// Com'è andato il ritorno delle modifiche. `actions` dice come rimettere quelle di prima, dopo aver annullato
/// l'operazione.
#[derive(Debug)]
pub enum Restored {
    Back {
        actions: Vec<Inverse>,
    },
    /// Sono rimaste nello stash.
    Stashed {
        actions: Vec<Inverse>,
    },
    /// Sono nella cartella, ma di alcuni file l'utente deve scegliere una versione. Lo stash resta finché non ha
    /// finito.
    ToChoose(Box<Returned>),
}

/// Modifiche tornate dove si scontrano con ciò che è arrivato.
#[derive(Debug, Clone)]
pub struct Returned {
    pub stash: CommitId,
    /// Copia esatta. Manca se le ha messe da parte un altro processo.
    pub work: Option<LocalWork>,
    /// File cambiati fuori da quelli dello stash.
    pub also_changed: Option<ChosenFiles>,
}

impl Parked {
    /// L'operazione è riuscita: le modifiche tornano sopra al suo risultato. Se non ci stanno restano nello
    /// stash, e la cartella rimane com'è. O sceglie l'utente, se chi le ha messe da parte ha voluto così.
    pub async fn restore(self, turn: &ChangeTurn) -> Result<Restored, OperationError> {
        if self.is_taken_back(turn).await? {
            return Ok(Restored::Back {
                actions: Vec::new(),
            });
        }
        let status = read_status(turn.git().reader(), turn.layout()).await?;
        let lets_choose = self.note.as_ref().is_some_and(|it| it.reason.lets_choose());
        let applied = if lets_choose {
            self.apply_everywhere(turn, &status).await?
        } else {
            self.apply(turn, &status).await?.map(|it| (it, false))
        };
        if let Some((applied, has_conflicts)) = applied {
            let also_changed = applied.also_changed;
            if has_conflicts {
                let returned = Returned {
                    stash: self.stash,
                    work: self.work,
                    also_changed,
                };
                return Ok(Restored::ToChoose(Box::new(returned)));
            }
            let actions = match &self.work {
                // Tornando indietro si riscrive la copia esatta, al posto di ciò che ne è derivato.
                Some(work) => {
                    work.announce_again(turn).await;
                    let back = WorkReturn::after_git(turn, work.clone(), also_changed).await?;
                    vec![Inverse::RestoreWork(Box::new(back))]
                }
                None => Vec::new(),
            };
            self.forget(turn).await;
            return Ok(Restored::Back { actions });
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
        Ok(Restored::Stashed { actions })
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

    /// Come [`Self::apply`], ma dove le modifiche si scontrano con ciò che è arrivato le lascia nella cartella, in
    /// conflitto. Dice anche se ce ne sono.
    async fn apply_everywhere(
        &self,
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
    ) -> Result<Option<(Applied, bool)>, OperationError> {
        if !turn.is_still_trusted().await {
            return Ok(None);
        }
        let applied = apply_on_top(turn, status, self.stash).await?;
        let is_applied = match &applied.outcome {
            Ok(Rewrite::Done | Rewrite::Conflicts) => true,
            Ok(Rewrite::Blocked { .. }) => applied.lacks_only_new,
            _ => false,
        };
        let settled = if is_applied {
            settle_stash(turn.git(), turn.layout(), self.stash).await
        } else {
            tracing::info!(outcome = ?applied.outcome, "the local changes stay in a stash");
            applied.take_away(turn).await?;
            return Ok(None);
        };
        match settled {
            // Senza scontri, ciò che era in stage e non può tornarci resta solo nello stash: come sempre.
            Ok(settled) if settled.has_conflicts || settled.is_whole => {
                Ok(Some((applied, settled.has_conflicts)))
            }
            other => {
                tracing::info!(outcome = ?other, "the local changes stay in a stash");
                applied.take_away(turn).await?;
                Ok(None)
            }
        }
    }
}
