//! Modifiche locali d'intralcio: si mettono da parte in uno stash e si rimettono a posto alla fine.
//!
//! La regola è una: lo stash si elimina solo quando le modifiche sono di nuovo nella cartella, tutte. In
//! ogni altro caso restano lì, intere, e all'utente lo si dice.

mod copies;
mod giving_back;
mod note;
mod record;
mod restore;

use std::sync::{Mutex, PoisonError};

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    ChosenFiles, CommitId, ErrorCode, OperationError, PausedOperation, WorkTreeStatus,
};
use talea_git::{Clearing, GitError, Reach, SavedFiles, Stamps, clear_files, drop_stash};

use self::note::Note;
pub use self::note::{
    Reason, WaitingStashes, forget_left_behind, is_left_behind, read_waiting_stashes,
};
pub use self::record::stash_files;
pub use self::restore::{Restored, Returned, Surroundings};
use super::ChangeTurn;
use super::local_work::LocalWork;
use super::unregistered::{Fate, keep_what_a_stash_loses, keep_whole};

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
    /// I file che lo stash non contiene interi, com'erano: ciò che toglie un filtro. Se le modifiche non tornano subito
    /// vanno nel cestino. Mancano quelli che ci sono finiti prima ancora di cominciare.
    unregistered: SavedFiles,
    /// Vero se ci sono già, e alla fine l'utente lo saprà.
    are_in_trash: bool,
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
        fate: Fate<'_>,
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
        let mut parked = Self {
            stash,
            work: None,
            note,
            is_noted,
            unregistered: SavedFiles::default(),
            are_in_trash: false,
        };
        match keep_what_a_stash_loses(turn, &work, fate).await {
            Ok(unregistered) => parked.unregistered = unregistered,
            Err(error) => {
                // La cartella è ancora com'era.
                parked.forget(turn).await;
                return Err(error);
            }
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
        parked.work = Some(work);
        let error = match (cleared, is_whole) {
            (Ok(()), _) => return Ok(Some(parked)),
            (Err(error), Ok(true)) => {
                parked.forget(turn).await;
                return Err(error.into());
            }
            (Err(error), Ok(false)) => error.to_string(),
            (Err(_), Err(error)) => error.to_string(),
        };
        keep_whole(turn, &parked.unregistered).await;
        Err(stashed(&error))
    }

    /// Falso se fra le modifiche ce n'è una salvata dopo che si era guardato che cosa contenessero.
    pub fn is_as_seen(&self, seen: &Stamps) -> bool {
        let mut files = self.work.iter().flat_map(|work| {
            let files = work.files().iter();
            files.map(|path| (path, work.stamps().of_file(path)))
        });
        files.all(|(path, stamp)| !seen.knows(path) || seen.of_file(path) == stamp)
    }

    /// L'operazione si è fermata: le modifiche torneranno quando finisce. Nel frattempo Talea può chiudersi.
    pub async fn wait(mut self, turn: &ChangeTurn) {
        if !self.are_in_trash {
            keep_whole(turn, &self.unregistered).await;
            self.are_in_trash = true;
        }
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
        let (work, unregistered) =
            known.map_or_else(Default::default, |known| (known.work, known.unregistered));
        let parked = Self {
            stash: note.stash,
            work,
            note: Some(note),
            is_noted,
            unregistered,
            // Da quando hanno cominciato ad aspettare.
            are_in_trash: true,
        };
        Ok((!parked.is_taken_back(turn).await?).then_some(parked))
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
        let (git, layout) = (turn.git(), turn.layout());
        if let Err(error) = drop_stash(git, layout, self.stash).await {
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
