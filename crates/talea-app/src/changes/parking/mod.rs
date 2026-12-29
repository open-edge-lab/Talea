//! Modifiche locali d'intralcio: si mettono da parte in uno stash e si rimettono a posto alla fine.
//!
//! La regola è una: lo stash si elimina solo quando le modifiche sono di nuovo nella cartella, tutte. In
//! ogni altro caso restano lì, intere, e all'utente lo si dice.

mod note;
mod record;
mod restore;

use std::sync::{Mutex, PoisonError};

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    ChosenFiles, CommitId, ErrorCode, OperationError, PausedOperation, WorkTreeStatus,
};
use talea_git::{
    Clearing, GitError, Reach, Stamps, StashPlace, clear_files, drop_stash_at, is_among_stashes,
    read_status, store_stash,
};

use self::note::Note;
pub use self::note::{
    Reason, WaitingStashes, forget_left_behind, is_left_behind, read_waiting_stashes,
};
pub use self::record::stash_files;
pub use self::restore::{Restored, Returned, Surroundings};
use super::ChangeTurn;
use super::local_work::LocalWork;
use super::stash::{KnownStash, is_in_the_folder};
use super::work_return::are_free;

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
    /// Falso se non si è riusciti a scrivere l'appunto: se ne ricorda solo questo processo.
    is_noted: bool,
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
        let title = reason
            .as_ref()
            .map_or_else(|| Reason::moving().title(), Reason::title);
        let Some((files, work, stash)) = stash_files(turn, status, files, Some(title)).await?
        else {
            return Ok(None);
        };
        let (git, layout) = (turn.git(), turn.layout());
        let note = reason.map(|reason| Note { stash, reason });
        let written = note.as_ref().map_or(Ok(()), |note| note.write(layout));
        let is_noted = written.is_ok();
        if let Err(error) = written {
            // Restano comunque nell'elenco degli stash.
            tracing::warn!(%error, "the waiting stash was not written down");
        }
        // Solo ora che sono al sicuro.
        let cleared = clear_files(git, layout, &files, work.stamps(), Clearing::AllOrNone).await;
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
            is_noted,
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

    /// Falso se fra le modifiche ce n'è una salvata dopo che si era guardato che cosa contenessero.
    pub fn is_as_seen(&self, seen: &Stamps) -> bool {
        let mut files = self.work.iter().flat_map(|work| {
            let files = work.files().iter();
            files.map(|path| (path, work.stamps().of_file(path)))
        });
        files.all(|(path, stamp)| !seen.knows(path) || seen.of_file(path) == stamp)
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
        // Un appunto rimasto da un'altra operazione non riguarda questa. Se non si è riusciti a scriverlo, chi ha messo
        // da parte le modifiche se ne ricorda; se invece non c'è più, qualcuno le ha già sistemate.
        let remembered = known.as_ref().filter(|known| !known.is_noted);
        let remembered = remembered.and_then(|known| known.note.clone());
        let remembered = remembered.filter(|note| note.reason.is_same(&reason));
        let found = Note::find(layout, &reason);
        let is_noted = found.is_some();
        let Some(note) = found.or(remembered) else {
            return Ok(None);
        };
        let known = known.filter(|known| known.stash == note.stash);
        let parked = Self {
            stash: note.stash,
            work: known.and_then(|known| known.work),
            note: Some(note),
            is_noted,
        };
        Ok((!parked.is_taken_back(turn).await?).then_some(parked))
    }

    /// L'operazione non è riuscita: le modifiche tornano com'erano, o restano tutte nello stash.
    pub async fn give_back(self, turn: &ChangeTurn) -> Result<(), OperationError> {
        if self.is_taken_back(turn).await? {
            return Ok(());
        }
        let files = self.work.iter().flat_map(|work| work.files().iter());
        let seen = Stamps::of(turn.layout(), files);
        let status = read_status(turn.git().reader(), turn.layout()).await?;
        // Se l'operazione si è fermata a metà, e non si è potuto rimediare, si è ancora su un altro commit.
        let base = self.work.as_ref().and_then(LocalWork::head);
        if base == status.head.commit() && self.is_free(turn, &status).await? {
            return self.put_back_exactly(turn, &seen).await;
        }
        let stash = KnownStash::read(turn, self.stash).await?;
        match self.apply(turn, &status, &stash).await? {
            Some(_) => {
                self.forget(turn).await;
                Ok(())
            }
            None => Err(stashed("they do not fit any more")),
        }
    }

    /// Vero se intanto l'utente le ha riprese da sé, con il terminale: nella cartella ci sono già, identiche.
    ///
    /// Se lo stash è stato solo eliminato torna fra gli altri: `git stash drop` toglie il più recente, e l'utente non
    /// sa che è questo.
    async fn is_taken_back(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        if is_among_stashes(git.reader(), layout, self.stash).await? {
            return Ok(false);
        }
        let is_there = is_in_the_folder(turn, self.stash).await?;
        if !is_there {
            let reason = self.note.as_ref().map(|note| &note.reason);
            let title = reason.map_or_else(|| Reason::moving().title(), Reason::title);
            store_stash(git, layout, self.stash, title).await?;
        } else if let Some(note) = &self.note {
            note.remove(layout);
        }
        Ok(is_there)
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
            if let Err(problem) = work.take_away(turn).await {
                tracing::error!(%problem, "some of the local changes are both here and in a stash");
            }
            return Err(stashed(&error.to_string()));
        }
        self.forget(turn).await;
        Ok(())
    }

    /// Resta fra gli stash solo se contiene ciò che l'utente ha scritto per risolvere dei conflitti. Nessuno lo
    /// riprenderà da solo.
    pub async fn leave_only_choices(self, turn: &ChangeTurn, has_choices: bool) {
        if !has_choices {
            return self.forget(turn).await;
        }
        if let Some(note) = &self.note {
            note.remove(turn.layout());
        }
    }

    /// Le modifiche sono al loro posto: lo stash non serve più.
    pub async fn forget(self, turn: &ChangeTurn) {
        let place = StashPlace::find(turn.git().reader(), turn.layout(), self.stash).await;
        self.forget_at(turn, place).await;
    }

    /// Come [`Self::forget`], se si è già cercato dov'è.
    async fn forget_at(self, turn: &ChangeTurn, place: Result<StashPlace, GitError>) {
        let (git, layout) = (turn.git(), turn.layout());
        let dropped = async { drop_stash_at(git, layout, place?).await };
        if let Err(error) = dropped.await {
            tracing::warn!(%error, "the local changes are back, but also in a stash");
        }
        if let Some(note) = &self.note {
            note.remove(layout);
        }
    }
}

pub(super) fn stashed(reason: &str) -> OperationError {
    let detail = format!("the local changes are still in a stash: {reason}");
    OperationError::new(ErrorCode::LocalChangesStashed, detail)
}
