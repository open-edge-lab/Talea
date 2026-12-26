//! Modifiche locali d'intralcio: si mettono da parte in uno stash e si rimettono a posto alla fine.
//!
//! Se l'operazione si ferma sui conflitti aspettano che finisca. Quale stash le contiene è scritto fra i
//! dati di git: così tornano anche se nel frattempo Talea è stata chiusa.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ChosenFiles, CommitId, Head, OperationError, RepositoryLayout, WorkTreeStatus};
use talea_git::{
    Rewrite, apply_stash, drop_stash, push_stash, read_references, read_status, remove_files,
    restore_last_commit, stash_files,
};

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope, changed_files, choose};
use crate::undo::Inverse;

/// Come compare nell'elenco degli stash, se le modifiche ci restano.
const MESSAGE: &str = "Talea: local changes put aside";

/// File fra i dati di git con lo stash che aspetta la fine dell'operazione in pausa.
const WAITING: &str = "talea-waiting-stash";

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
    /// Lascia la cartella senza modifiche. Niente se non ce n'erano.
    pub async fn put_aside(
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
    ) -> Result<Option<Self>, OperationError> {
        let Some(files) = choose(changed_files(status))? else {
            return Ok(None);
        };
        let work = LocalWork::keep(turn, files, Scope::FilesAndStage).await?;
        match push_stash(turn.git(), turn.layout(), Some(MESSAGE)).await {
            Ok(stash) => Ok(stash.map(|stash| Self {
                stash,
                work: Some(work),
            })),
            Err(error) => {
                work.put_back(turn).await;
                Err(error.into())
            }
        }
    }

    /// L'operazione si è fermata: le modifiche torneranno quando finisce.
    pub fn wait(self, turn: &ChangeTurn) {
        let place = waiting_place(turn.layout());
        if let Err(error) = std::fs::write(&place, format!("{}\n", self.stash)) {
            // Restano comunque nell'elenco degli stash.
            tracing::warn!(%error, "the waiting stash was not written down");
        }
        turn.repository().waiting().replace(Some(self));
    }

    /// Modifiche che aspettavano la fine dell'operazione partita da `start`.
    pub async fn take_waiting(
        turn: &ChangeTurn,
        start: &Head,
    ) -> Result<Option<Self>, OperationError> {
        let known = turn.repository().waiting().replace(None);
        let place = waiting_place(turn.layout());
        let Ok(written) = std::fs::read_to_string(&place) else {
            return Ok(None);
        };
        let stash = CommitId::parse(written.trim_end());
        // Se l'operazione è stata conclusa altrove lo stash può non esserci più, o partire da un altro
        // commit: allora non riguarda questa.
        let references = read_references(turn.git().reader(), turn.layout()).await?;
        let mut stashes = references.stashes.into_iter();
        let is_waiting =
            stashes.any(|known| Some(known.commit) == stash && Some(known.base) == start.commit());
        if let Err(error) = std::fs::remove_file(&place) {
            tracing::warn!(%error, "the note about a waiting stash was not removed");
        }
        let work = known
            .filter(|known| Some(known.stash) == stash)
            .and_then(|known| known.work);
        Ok(stash
            .filter(|_| is_waiting)
            .map(|stash| Self { stash, work }))
    }

    /// L'operazione non è riuscita: le modifiche tornano com'erano.
    pub async fn give_back(self, turn: &ChangeTurn) {
        let Some(work) = &self.work else {
            if let Err(error) = self.restore(turn, Vec::new()).await {
                tracing::error!(%error, "the local changes are still in a stash");
            }
            return;
        };
        // Identiche, senza passare dallo stash.
        work.put_back(turn).await;
        if let Err(error) = drop_stash(turn.git(), turn.layout(), self.stash).await {
            tracing::warn!(%error, "the local changes are back, but also in a stash");
        }
    }

    /// L'operazione è riuscita: le modifiche tornano sopra al suo risultato. Se vanno in conflitto
    /// restano nello stash e la cartella rimane pulita.
    ///
    /// `back` riporta indietro l'operazione, e qui si completa con le modifiche.
    pub async fn restore(
        self,
        turn: &ChangeTurn,
        back: Vec<Inverse>,
    ) -> Result<Restored, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let Self { stash, work } = self;
        let names = stash_files(git.reader(), layout, stash).await?;
        let files = choose(names.iter().map(String::as_str))?;
        let files = work.as_ref().map(|work| work.files().clone()).or(files);
        let is_back = match apply_stash(git, layout, stash).await {
            Ok(Rewrite::Done) => true,
            Ok(_) => false,
            Err(error) => {
                tracing::warn!(%error, "the local changes stay in a stash");
                false
            }
        };
        if is_back {
            drop_stash(git, layout, stash).await?;
        } else if let Some(files) = &files {
            clear_local_changes(turn, files).await?;
        }
        let is_work_stashed = !is_back;
        let (Some(files), Some(work)) = (files, work) else {
            // Senza la copia esatta si annulla solo l'operazione: le modifiche restano dove sono.
            return Ok(Restored {
                actions: back,
                is_work_stashed,
            });
        };
        let mut actions = Vec::new();
        if is_back {
            // Tornando indietro la cartella deve essere pulita, come quando l'operazione è partita.
            actions.push(Inverse::ClearLocalChanges { files });
        }
        actions.extend(back);
        actions.extend(work.way_back(turn).await?);
        if !is_back {
            actions.push(Inverse::DropStash { stash });
        }
        Ok(Restored {
            actions,
            is_work_stashed,
        })
    }
}

fn waiting_place(layout: &RepositoryLayout) -> PathBuf {
    layout.git_dir().join(WAITING)
}

/// Com'è andato il ritorno delle modifiche.
#[derive(Debug)]
pub struct Restored {
    /// Come annullare tutto, operazione compresa.
    pub actions: Vec<Inverse>,
    /// Vero se le modifiche sono rimaste nello stash.
    pub is_work_stashed: bool,
}

/// Riporta la cartella all'ultimo commit. Fra i file nuovi toglie solo quelli indicati, di cui chi chiama
/// ha una copia.
pub async fn clear_local_changes(
    turn: &ChangeTurn,
    files: &ChosenFiles,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    restore_last_commit(git, layout).await?;
    let status = read_status(git.reader(), layout).await?;
    let known: BTreeSet<_> = files.names().collect();
    let new = status.untracked.iter().map(String::as_str);
    if let Some(new) = choose(new.filter(|name| known.contains(name)))? {
        remove_files(layout, &new)?;
    }
    Ok(())
}
