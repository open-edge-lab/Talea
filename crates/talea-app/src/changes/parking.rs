//! Modifiche locali d'intralcio: si mettono da parte in uno stash e si rimettono a posto alla fine.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{ChosenFiles, CommitId, ErrorCode, OperationError, WorkTreeStatus};
use talea_git::{
    Rewrite, apply_stash, drop_stash, push_stash, read_status, remove_files, restore_last_commit,
};

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope, changed_files, choose};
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
    work: LocalWork,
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
            Ok(stash) => Ok(stash.map(|stash| Self { stash, work })),
            Err(error) => {
                work.put_back(turn).await;
                Err(error.into())
            }
        }
    }

    /// L'operazione non è riuscita: le modifiche tornano identiche, senza passare dallo stash.
    pub async fn give_back(self, turn: &ChangeTurn) {
        self.work.put_back(turn).await;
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
        let files = work.files().clone();
        let is_back = match apply_stash(git, layout, stash).await {
            Ok(Rewrite::Done) => true,
            Ok(Rewrite::Blocked { .. } | Rewrite::Conflicts) => false,
            Err(error) => {
                tracing::warn!(%error, "the local changes stay in a stash");
                false
            }
        };
        let mut actions = Vec::new();
        if is_back {
            drop_stash(git, layout, stash).await?;
            // Tornando indietro la cartella deve essere pulita, come quando l'operazione è partita.
            actions.push(Inverse::ClearLocalChanges {
                files: files.clone(),
            });
        } else {
            clear_local_changes(turn, &files).await?;
        }
        actions.extend(back);
        actions.extend(work.way_back(turn).await?);
        if !is_back {
            actions.push(Inverse::DropStash { stash });
        }
        Ok(Restored {
            actions,
            is_work_stashed: !is_back,
        })
    }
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

/// File d'intralcio anche senza le modifiche locali: di solito sono ignorati, e git non li mette da parte.
pub fn still_in_the_way(files: &[String]) -> OperationError {
    let detail = format!("these files would be overwritten: {}", files.join(", "));
    OperationError::new(ErrorCode::FilesInTheWay, detail)
}
