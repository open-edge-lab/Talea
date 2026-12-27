//! Modifiche locali d'intralcio: si mettono da parte in uno stash e si rimettono a posto alla fine.
//!
//! La regola è una: lo stash si elimina solo quando le modifiche sono di nuovo nella cartella, tutte. In
//! ogni altro caso restano lì, intere, e all'utente lo si dice.

mod note;
mod record;

use std::sync::{Mutex, PoisonError};

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    ChosenFiles, CommitId, ErrorCode, OperationError, PausedOperation, WorkTreeStatus,
};
use talea_git::{
    GitError, Reach, Rewrite, Stamps, clear_files, drop_stash, list_stashes, read_status,
};

use self::note::Note;
pub use self::note::{Reason, forget_left_behind, read_left_behind};
pub use self::record::stash_files;
use super::ChangeTurn;
use super::local_work::{ChangedFiles, LocalWork, choose};
use super::stash::{Applied, apply_on_top};
use super::work_return::{WorkReturn, are_free};
use crate::undo::Inverse;

/// Come compare nell'elenco degli stash, se le modifiche ci restano.
const MESSAGE: &str = "Talea: local changes put aside";

/// Che cosa fare delle modifiche locali.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LocalChanges {
    /// Restano dove sono. Se sono d'intralcio l'operazione non parte.
    Keep,
    /// Si mettono da parte, e alla fine tornano al loro posto.
    PutAside,
}

/// Modifiche messe da parte.
#[derive(Debug)]
pub struct Parked {
    stash: CommitId,
    /// Copia esatta, per tornare indietro. Manca se le ha messe da parte un altro processo.
    work: Option<LocalWork>,
    /// Manca se a ricordarsene basta chi le ha messe da parte.
    note: Option<Note>,
}

/// Copia esatta delle modifiche che aspettano la fine di un'operazione in pausa.
#[derive(Debug, Default)]
pub struct WaitingChanges(Mutex<Option<Parked>>);

impl WaitingChanges {
    fn replace(&self, parked: Option<Parked>) -> Option<Parked> {
        // Dentro c'è un solo valore, sempre valido.
        let mut current = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *current, parked)
    }
}

impl Parked {
    /// Mette da parte tutte le modifiche locali. Niente se non ce ne sono.
    pub async fn put_everything_aside(
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
        reason: Reason,
    ) -> Result<Option<Self>, OperationError> {
        let files = ChangedFiles::of(status).all();
        Self::put_aside(turn, status, choose(files)?, Some(reason)).await
    }

    /// Mette da parte le modifiche di alcuni file, che tornano come nell'ultimo commit. Con `reason` se ne
    /// prende nota: se Talea si chiude si ritrovano.
    pub async fn put_aside(
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
        files: Option<ChosenFiles>,
        reason: Option<Reason>,
    ) -> Result<Option<Self>, OperationError> {
        let names = files.iter().flat_map(ChosenFiles::names);
        // Finché sono da parte vale la versione dell'ultimo commit, e l'operazione deve ancora cominciare.
        turn.git().beware_of_files(names, Reach::ManyCommands)?;
        let Some((files, work, stash)) = stash_files(turn, status, files, Some(MESSAGE)).await?
        else {
            return Ok(None);
        };
        let (git, layout) = (turn.git(), turn.layout());
        let note = reason.map(|reason| Note { stash, reason });
        if let Some(note) = &note
            && let Err(error) = note.write(layout)
        {
            // Restano comunque nell'elenco degli stash.
            tracing::warn!(%error, "the waiting stash was not written down");
        }
        // Solo ora che sono al sicuro.
        let cleared = clear_files(git, layout, &files, Some(work.stamps())).await;
        let is_whole = match &cleared {
            Ok(()) => Ok(true),
            Err(failure) => {
                // Se la copia era vecchia i file sono rimasti dov'erano.
                let is_touched = !matches!(failure, GitError::Outdated { .. });
                work.undo_clearing(turn, |_| is_touched).await
            }
        };
        let parked = Self {
            stash,
            work: Some(work),
            note,
        };
        match (cleared, is_whole) {
            (Ok(()), _) => Ok(Some(parked)),
            (Err(error), Ok(true)) => {
                parked.forget(turn).await;
                Err(error.into())
            }
            (Err(error), Ok(false)) => Err(stashed(&error.to_string())),
            (Err(_), Err(error)) => Err(stashed(&error.to_string())),
        }
    }

    /// L'operazione si è fermata: le modifiche torneranno quando finisce.
    pub fn wait(self, turn: &ChangeTurn) {
        turn.repository().waiting().replace(Some(self));
    }

    /// Modifiche che aspettavano la fine di un'operazione.
    pub async fn take_waiting(
        turn: &ChangeTurn,
        paused: &PausedOperation,
    ) -> Result<Option<Self>, OperationError> {
        let known = turn.repository().waiting().replace(None);
        let layout = turn.layout();
        let Some(reason) = Reason::of(paused) else {
            return Ok(None);
        };
        // Un appunto rimasto da un'altra operazione non riguarda questa. E se non si è riusciti a scriverlo,
        // chi ha messo da parte le modifiche se ne ricorda.
        let remembered = known.as_ref().and_then(|known| known.note.clone());
        let remembered = remembered.filter(|note| note.reason == reason);
        let Some(note) = Note::find(layout, &reason).or(remembered) else {
            return Ok(None);
        };
        let stashes = list_stashes(turn.git().reader(), layout).await?;
        if !stashes.contains(&note.stash) {
            // Le ha già riprese qualcun altro.
            note.remove(layout);
            return Ok(None);
        }
        let known = known.filter(|known| known.stash == note.stash);
        Ok(Some(Self {
            stash: note.stash,
            work: known.and_then(|known| known.work),
            note: Some(note),
        }))
    }

    /// L'operazione non è riuscita: le modifiche tornano com'erano, o restano tutte nello stash.
    pub async fn give_back(self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let files = self.work.iter().flat_map(|work| work.files().iter());
        let seen = Stamps::of(turn.layout(), files);
        let status = read_status(turn.git().reader(), turn.layout()).await?;
        // Se l'operazione si è fermata a metà, e non si è potuto rimediare, si è ancora su un altro commit.
        let base = self.work.as_ref().and_then(LocalWork::head);
        if base == status.head.commit() && self.is_free(turn, &status).await? {
            return self.put_back_exactly(turn, &seen).await;
        }
        match self.apply(turn, &status).await? {
            Some(_) => {
                self.forget(turn).await;
                Ok(())
            }
            None => Err(stashed("they do not fit any more")),
        }
    }

    /// Vero se c'è la copia esatta, e al posto dei suoi file non c'è altro: riscriverli lo perderebbe.
    async fn is_free(
        &self,
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
    ) -> Result<bool, OperationError> {
        match &self.work {
            Some(work) => are_free(turn, status, work.files().names()).await,
            None => Ok(false),
        }
    }

    /// Rimette le modifiche identiche, senza passare dallo stash. Se un file non si può riscrivere restano
    /// tutte lì: metà nella cartella e metà nello stash non servirebbero a nessuno.
    async fn put_back_exactly(
        self,
        turn: &ChangeTurn,
        seen: &Stamps,
    ) -> Result<(), OperationError> {
        let Some(work) = &self.work else {
            return Err(stashed("there is no exact copy"));
        };
        if let Err(error) = work.put_back(turn, seen).await {
            if let Err(problem) = clear_files(turn.git(), turn.layout(), work.files(), None).await {
                tracing::error!(%problem, "some of the local changes are both here and in a stash");
            }
            return Err(stashed(&error.to_string()));
        }
        self.forget(turn).await;
        Ok(())
    }

    /// L'operazione è riuscita: le modifiche tornano sopra al suo risultato. Se non ci stanno restano nello
    /// stash, e la cartella rimane com'è.
    pub async fn restore(self, turn: &ChangeTurn) -> Result<Restored, OperationError> {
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

    /// Le modifiche sono al loro posto: lo stash non serve più.
    pub async fn forget(self, turn: &ChangeTurn) {
        let (git, layout) = (turn.git(), turn.layout());
        if let Err(error) = drop_stash(git, layout, self.stash).await {
            tracing::warn!(%error, "the local changes are back, but also in a stash");
        }
        if let Some(note) = &self.note {
            note.remove(layout);
        }
    }

    /// Applica lo stash alla cartella, che è come dice `status`. Se non riesce del tutto rimette ogni cosa
    /// com'era, e non restituisce nulla.
    async fn apply(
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

pub(super) fn stashed(reason: &str) -> OperationError {
    let detail = format!("the local changes are still in a stash: {reason}");
    OperationError::new(ErrorCode::LocalChangesStashed, detail)
}

/// Com'è andato il ritorno delle modifiche.
#[derive(Debug)]
pub struct Restored {
    /// Come rimettere le modifiche di prima, dopo aver annullato l'operazione.
    pub actions: Vec<Inverse>,
    /// Vero se le modifiche sono rimaste nello stash.
    pub is_work_stashed: bool,
}
