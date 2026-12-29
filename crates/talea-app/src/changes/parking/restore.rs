//! Ritorno delle modifiche messe da parte, quando l'operazione è riuscita.

use talea_core::{ChosenFiles, CommitId, OperationError, WorkTreeStatus};
use talea_git::{GitError, Rewrite, StashVersions, is_among_stashes, read_status, settle_stash};

use super::Parked;
use crate::changes::ChangeTurn;
use crate::changes::local_work::LocalWork;
use crate::changes::stash::{Applied, KnownStash, apply_on_top};
use crate::changes::unregistered::keep_whole;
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

/// Che cosa si trova chi riporta le modifiche, un attimo prima di farlo.
#[derive(Debug)]
pub struct Surroundings {
    status: WorkTreeStatus,
    stash: KnownStash,
    /// Falso se lo stash non è più fra gli altri.
    is_waiting: bool,
}

impl Parked {
    /// Da guardare a operazione finita.
    pub async fn look_around(&self, turn: &ChangeTurn) -> Result<Surroundings, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let (is_waiting, status, stash) = tokio::try_join!(
            is_among_stashes(git, layout, self.stash),
            read_status(git, layout),
            KnownStash::read(turn, self.stash),
        )?;
        Ok(Surroundings {
            status,
            stash,
            is_waiting,
        })
    }

    /// L'operazione è riuscita: le modifiche tornano sopra al suo risultato. Se non ci stanno restano nello
    /// stash, e la cartella rimane com'è. O sceglie l'utente, se chi le ha messe da parte ha voluto così.
    pub async fn restore(
        self,
        turn: &ChangeTurn,
        surroundings: Result<Surroundings, OperationError>,
    ) -> Result<Restored, OperationError> {
        let unregistered = self.unregistered.clone();
        let restored = async { self.bring_back(turn, surroundings?).await };
        let restored = restored.await;
        if matches!(restored, Ok(Restored::Stashed { .. }) | Err(_)) {
            keep_whole(turn, &unregistered).await;
        }
        restored
    }

    async fn bring_back(
        self,
        turn: &ChangeTurn,
        surroundings: Surroundings,
    ) -> Result<Restored, OperationError> {
        let Surroundings {
            status,
            stash,
            is_waiting,
        } = surroundings;
        if !is_waiting && self.is_taken_back(turn).await? {
            return Ok(Restored::Back {
                actions: Vec::new(),
            });
        }
        let lets_choose = self.note.as_ref().is_some_and(|it| it.reason.lets_choose());
        let applied = if lets_choose {
            self.apply_everywhere(turn, &status, &stash).await?
        } else {
            let applied = self.apply(turn, &status, &stash).await?;
            applied.map(|it| (it, false))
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
            // Solo ora che si può tornare indietro senza.
            self.forget(turn).await;
            return Ok(Restored::Back { actions });
        }
        let mut actions = Vec::new();
        // Se durante la pausa l'utente ha modificato gli stessi file, tornando indietro li perderebbe: allora
        // si annulla solo l'operazione.
        if let Some(work) = &self.work {
            // Prima si ricorda com'è la cartella, e poi si guarda se è libera: ciò che l'utente ha salvato mentre le
            // modifiche provavano a tornare sembrerebbe scritto dall'operazione, e tornando indietro sparirebbe.
            let back = WorkReturn::prepare(turn, work.clone(), None).await?;
            let now = read_status(turn.git().reader(), turn.layout()).await?;
            if self.is_free(turn, &now).await? {
                actions.push(Inverse::RestoreWork(Box::new(back)));
                actions.push(Inverse::DropStash { stash: self.stash });
            }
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
        stash: &KnownStash,
    ) -> Result<Option<Applied>, OperationError> {
        if !turn.is_still_trusted().await {
            // Per scrivere i file partirebbero programmi che l'utente non ha visto. Li vedrà quando
            // riprenderà le modifiche dallo stash.
            return Ok(None);
        }
        // In un'allocazione a sé: è grande.
        let applied = Box::pin(apply_on_top(turn, status, stash)).await?;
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
        stash: &KnownStash,
    ) -> Result<Option<(Applied, bool)>, OperationError> {
        if !turn.is_still_trusted().await {
            return Ok(None);
        }
        // Le versioni da confrontare vengono solo da commit: si leggono mentre git lavora.
        let (git, layout) = (turn.git(), turn.layout());
        let versions = async {
            match status.head.commit() {
                Some(head) => StashVersions::read(git.reader(), layout, self.stash, head)
                    .await
                    .map(Some),
                None => Ok(None),
            }
        };
        let (applied, versions) =
            tokio::join!(Box::pin(apply_on_top(turn, status, stash)), versions);
        let applied = applied?;
        // Se intanto è arrivato un altro commit, ciò che era in stage si confronta con quello.
        let versions = match applied.head {
            Some(head) if applied.head != status.head.commit() => {
                let versions = StashVersions::read(git.reader(), layout, self.stash, head);
                versions.await.map(Some)
            }
            _ => versions,
        };
        let is_applied = match &applied.outcome {
            Ok(Rewrite::Done | Rewrite::Conflicts) => true,
            Ok(Rewrite::Blocked { .. }) => applied.lacks_only_new,
            _ => false,
        };
        let settled = if is_applied {
            match versions {
                Ok(Some(versions)) => settle_stash(git, layout, &versions).await,
                Ok(None) => Err(GitError::Outdated {
                    reason: "there is no commit to compare with".to_owned(),
                }),
                Err(error) => Err(error),
            }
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
