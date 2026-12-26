//! Modifiche locali d'intralcio: si mettono da parte in uno stash e si rimettono a posto alla fine.
//!
//! La regola è una: lo stash si elimina solo quando le modifiche sono di nuovo nella cartella, tutte. In
//! ogni altro caso restano lì, intere, e all'utente lo si dice.

mod note;

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{
    ChosenFiles, CommitId, ErrorCode, OperationError, PausedOperation, RepositoryPath,
    WorkTreeStatus,
};
use talea_git::{
    Rewrite, StashContent, clear_files, create_stash, drop_stash, is_work_file, list_stashes,
    read_status,
};

use self::note::Note;
pub use self::note::{Reason, forget_left_behind, read_left_behind};
use super::ChangeTurn;
use super::local_work::{ChangedFiles, LocalWork, Scope, choose, parse_all};
use super::stash::{Applied, apply_on_top};
use super::work_return::WorkReturn;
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
        let work = Some(work);
        let parked = Self { stash, work, note };
        // Solo ora che sono al sicuro.
        match clear_files(git, layout, &files).await {
            Ok(()) => Ok(Some(parked)),
            Err(error) => {
                parked.put_back_exactly(turn).await?;
                Err(error.into())
            }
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
        // Un appunto rimasto da un'altra operazione non riguarda questa.
        let note =
            Note::read(layout).filter(|note| Reason::of(paused).as_ref() == Some(&note.reason));
        let Some(note) = note else {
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
        let status = read_status(turn.git().reader(), turn.layout()).await?;
        let changed = ChangedFiles::of(&status).all();
        if self.is_free(&changed) {
            return self.put_back_exactly(turn).await;
        }
        match self.apply(turn, &status).await? {
            Some(_) => {
                self.forget(turn).await;
                Ok(())
            }
            None => Err(stashed("they do not fit any more")),
        }
    }

    /// Vero se c'è la copia esatta, e nessuno dei suoi file ha altre modifiche: riscriverli le perderebbe.
    fn is_free(&self, changed: &BTreeSet<&str>) -> bool {
        let work = self.work.as_ref();
        work.is_some_and(|work| !work.files().names().any(|name| changed.contains(name)))
    }

    /// Rimette le modifiche identiche, senza passare dallo stash. Se un file non si può riscrivere restano
    /// tutte lì: metà nella cartella e metà nello stash non servirebbero a nessuno.
    async fn put_back_exactly(self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let Some(work) = &self.work else {
            return Err(stashed("there is no exact copy"));
        };
        if let Err(error) = work.put_back(turn).await {
            if let Err(problem) = clear_files(turn.git(), turn.layout(), work.files()).await {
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
                    let back = WorkReturn::prepare(turn, work.clone(), also).await?;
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
            && self.is_free(&ChangedFiles::of(&status).all())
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
            Ok(Rewrite::Done) => return Ok(Some(applied)),
            outcome => tracing::info!(?outcome, "the local changes stay in a stash"),
        }
        applied.take_away(turn).await?;
        Ok(None)
    }
}

/// Registra in uno stash le modifiche di alcuni file, e ne tiene una copia esatta. La cartella non cambia.
/// Niente se non c'è nulla che si possa mettere da parte.
pub async fn stash_files(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    files: Option<ChosenFiles>,
    message: Option<&str>,
) -> Result<Option<(ChosenFiles, LocalWork, CommitId)>, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let Some(files) = files else {
        return Ok(None);
    };
    let changed = ChangedFiles::of(status);
    let chosen: BTreeSet<_> = files.names().collect();
    let is_chosen = |name: &&str| chosen.contains(name);
    let tracked = parse_all(changed.tracked.into_iter().filter(is_chosen))?;
    let new = parse_all(changed.new.into_iter().filter(is_chosen))?;
    // Un file raggiunto attraverso un collegamento sta altrove: non appartiene a questo repository.
    let is_own = |path: &RepositoryPath| is_work_file(layout, path);
    let new: Vec<_> = new.into_iter().filter(is_own).collect();
    let Ok(files) = ChosenFiles::try_from([tracked.clone(), new.clone()].concat()) else {
        return Ok(None);
    };
    if status.head.commit().is_none() {
        let detail = "without commits the local changes cannot be put aside";
        return Err(OperationError::new(ErrorCode::NoCommits, detail));
    }
    let work = LocalWork::keep(turn, files.clone(), Scope::FilesAndStage(status)).await?;
    // Di solito in stage non c'è nulla, o solo il nome di un file nuovo, che uno stash non può ricordare.
    let staged = match (work.stage(), ChosenFiles::try_from(tracked.clone())) {
        (Some(stage), Ok(tracked)) if !status.staged.is_empty() => Some(stage.only(&tracked)),
        _ => None,
    };
    let content = StashContent {
        head: status.head.clone(),
        staged,
        tracked,
        new,
    };
    let stash = create_stash(git, layout, &content, message).await?;
    Ok(Some((files, work, stash)))
}

fn stashed(reason: &str) -> OperationError {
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
