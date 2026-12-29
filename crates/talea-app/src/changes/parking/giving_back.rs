//! Ritorno delle modifiche messe da parte, quando l'operazione non è riuscita: identiche, dov'erano.

use talea_core::{OperationError, WorkTreeStatus};
use talea_git::{Stamps, is_among_stashes, read_status, store_stash};

use super::{Parked, Reason, stashed};
use crate::changes::ChangeTurn;
use crate::changes::local_work::LocalWork;
use crate::changes::stash::{KnownStash, is_in_the_folder};
use crate::changes::unregistered::keep_whole;
use crate::changes::work_return::are_free;

impl Parked {
    /// L'operazione non è riuscita: le modifiche tornano com'erano, o restano tutte nello stash.
    pub async fn give_back(self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let unregistered = self.unregistered.clone();
        let outcome = self.bring_back_as_before(turn).await;
        if outcome.is_err() {
            keep_whole(turn, &unregistered).await;
        }
        outcome
    }

    async fn bring_back_as_before(self, turn: &ChangeTurn) -> Result<(), OperationError> {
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
    pub(super) async fn is_taken_back(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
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
    pub(super) async fn is_free(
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
}
