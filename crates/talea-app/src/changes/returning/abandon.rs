//! Abbandono: branch, stage e file tornano a prima del pull.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, ErrorCode, Head, OperationError, WorkTreeStatus};
use talea_git::{
    Arrival, ReturningStash, Rewrite, Stamps, drop_stash, find_overwritten_after, read_arriving,
    read_status, unstage_files,
};

use super::choices::{Choices, has_writing, is_unique};
use super::{Returning, forget, read_pause, returned_files};
use crate::changes::ChangeTurn;
use crate::changes::conflicts::forget_conflicts;
use crate::changes::local_work::{ChangedFiles, choose};
use crate::changes::parking::{Parked, Reason};
use crate::changes::paused::Abandonment;
use crate::changes::stash::{KnownStash, apply_on_top};
use crate::changes::unregistered::{Fate, telling_of_copies};
use crate::changes::work_return::WorkReturn;
use crate::undo::{Inverse, Leaving, go_back_through};

/// Torna a prima del pull. Ciò che l'utente ha scritto per risolvere i conflitti resta in uno stash.
pub async fn abandon_return(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<Abandonment, OperationError> {
    let status = read_status(turn.git().reader(), turn.layout()).await?;
    let pause = read_pause(turn, stash).await?;
    let known = turn.repository().returning().find(stash);
    let returned = known.as_ref().map(|known| &known.returned);
    let files = returned_files(turn, stash, returned).await?;
    let way = WayBack::find(&status, pause);
    if let Some(way) = &way {
        let files = way.blocked_by(turn, &status, files.as_ref()).await?;
        if !files.is_empty() {
            return Ok(Abandonment::Blocked { files });
        }
    }
    let Some(files) = files else {
        // Uno stash vuoto Talea non lo crea.
        forget(turn);
        return Ok(abandoned(turn, false, way.is_none(), false).await);
    };
    // Prima la copia, poi si guarda che cosa contengono: ciò che l'utente salva dopo si nota.
    let choices = Choices::keep(turn, &files).await?;
    let has_choices = match &known {
        Some(known) => has_writing(turn, known).await?,
        // Talea è stata chiusa, e non sa più com'erano tornati.
        None => is_unique(turn, stash, None, files.iter().cloned().collect()).await?,
    };
    let is_branch_back = way.is_some();
    let places = [
        status.head.commit(),
        way.as_ref().and_then(|way| way.to.commit()),
    ];
    let places: Vec<_> = places.into_iter().flatten().collect();
    let abandoning = Abandoning {
        turn,
        stash,
        files,
        seen: choices.stamps().clone(),
        has_choices,
    };
    let outcome = if let Some(way) = way {
        // In un'allocazione a sé: è grande.
        Box::pin(abandoning.go_back(way, known)).await
    } else {
        let left = telling_of_copies(turn, abandoning.leave_aside()).await;
        left.map(|()| true)
    };
    match outcome {
        Ok(is_work_stashed) => {
            forget(turn);
            forget_conflicts(turn);
            Ok(abandoned(turn, is_work_stashed, is_branch_back, has_choices).await)
        }
        Err(error) => {
            // Il pull è ancora lì, e con lui i conflitti: si può riprovare.
            choices.try_to_put_back(turn, &places).await;
            Err(error)
        }
    }
}

async fn abandoned(
    turn: &ChangeTurn,
    is_work_stashed: bool,
    is_branch_back: bool,
    has_choices: bool,
) -> Abandonment {
    Abandonment::Done {
        is_work_stashed,
        is_branch_back,
        stray_commits: 0,
        are_choices_stashed: has_choices,
        files_left_behind: Vec::new(),
        kept_in_trash: turn.kept_in_trash().take().await,
    }
}

/// Il branch com'era prima del pull.
struct WayBack {
    from: Head,
    to: Head,
}

impl WayBack {
    /// Niente se il branch non è più dove lo ha lasciato l'operazione: tornando indietro qualche commit resterebbe
    /// senza branch.
    fn find(status: &WorkTreeStatus, pause: ReturningStash) -> Option<Self> {
        let ReturningStash { moved, branch, .. } = pause;
        let [to, from] = moved?.map(|commit| Head::Branch {
            name: branch.clone(),
            commit,
        });
        (status.head == from).then_some(Self { from, to })
    }

    /// Altri file che l'utente ha cambiato nel frattempo, e che tornando indietro si perderebbero.
    async fn blocked_by(
        &self,
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
        returned: Option<&ChosenFiles>,
    ) -> Result<Vec<String>, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let commit = self.to.commit().map(|commit| commit.to_string());
        let arrivals = [commit.map_or(Arrival::Unknown, |commit| Arrival::Whole { commit })];
        let returned: BTreeSet<_> = returned.iter().flat_map(|files| files.names()).collect();
        let covered = find_overwritten_after(git, layout, &arrivals, &returned).await?;
        let arriving = read_arriving(git, layout, &arrivals).await;
        let arriving = arriving.unwrap_or_default();
        let changed = ChangedFiles::of(status).tracked.into_iter();
        let changed = changed.filter(|name| arriving.contains(*name));
        let files = changed.map(str::to_owned).chain(covered);
        let files = files.filter(|name| !returned.contains(name.as_str()));
        Ok(files.collect::<BTreeSet<_>>().into_iter().collect())
    }
}

struct Abandoning<'a> {
    turn: &'a ChangeTurn,
    stash: CommitId,
    /// Quelli tornati.
    files: ChosenFiles,
    /// Quando erano stati scritti, prima di guardare che cosa contengono.
    seen: Stamps,
    /// Vero se fra loro c'è qualcosa che ha scritto l'utente.
    has_choices: bool,
}

impl Abandoning<'_> {
    /// Finché ci sono dei conflitti non ci si può muovere, né si può mettere da parte nulla. I file restano come sono.
    async fn close_conflicts(&self) -> Result<WorkTreeStatus, OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        unstage_files(git, layout, &self.files).await?;
        Ok(read_status(git.reader(), layout).await?)
    }

    /// Fra quelli tornati, i file con delle modifiche.
    fn changed(&self, status: &WorkTreeStatus) -> Result<Option<ChosenFiles>, OperationError> {
        let changed = ChangedFiles::of(status).all();
        choose(self.files.names().filter(|name| changed.contains(name)))
    }

    /// Il branch resta dov'è, e le modifiche nello stash.
    async fn leave_aside(&self) -> Result<(), OperationError> {
        let status = self.close_conflicts().await?;
        let reason = Reason::undoing(self.has_choices);
        let files = self.changed(&status)?;
        let aside = Parked::put_aside(self.turn, &status, files, Some(reason), Fate::Leaving);
        let aside = aside.await?;
        let Some(aside) = aside else {
            return Ok(());
        };
        if !aside.is_as_seen(&self.seen) {
            aside.give_back(self.turn).await?;
            let detail = "a file was saved in the meantime, and would be left behind";
            return Err(OperationError::new(ErrorCode::FilesChanged, detail));
        }
        aside.leave_only_choices(self.turn, self.has_choices).await;
        Ok(())
    }

    /// Tutto com'era prima del pull. Dice se le modifiche sono rimaste nello stash.
    async fn go_back(
        &self,
        way: WayBack,
        known: Option<Returning>,
    ) -> Result<bool, OperationError> {
        let status = self.close_conflicts().await?;
        let WayBack { from, to } = way;
        if status.head != from {
            let detail = "a commit was created in the meantime, and would be left behind";
            return Err(OperationError::new(ErrorCode::FilesChanged, detail));
        }
        let (operation, returned) = match known {
            Some(known) => (known.operation, Some(known.returned)),
            None => (None, None),
        };
        let base = to.commit();
        let mut actions = match operation {
            Some((_, actions)) => actions,
            None => vec![Inverse::GoBack { from, to }],
        };
        let work = returned.and_then(|returned| Some((returned.work?, returned.also_changed)));
        // Mentre le si metteva da parte l'utente può aver creato un commit: lì sopra la copia esatta toglierebbe ciò
        // che contiene.
        let work = work.filter(|(work, _)| work.head() == base);
        let has_copy = work.is_some();
        if let Some((work, also_changed)) = work {
            let back = WorkReturn::prepare(self.turn, work, also_changed).await?;
            actions.push(Inverse::RestoreWork(Box::new(back)));
        }
        actions.sort_by_key(Inverse::is_about_a_name);
        let leaving = Leaving {
            files: self.changed(&status)?,
            seen: self.seen.clone(),
            holds_choices: self.has_choices,
        };
        let went = go_back_through(self.turn, &actions, status, leaving).await?;
        // Da qui in poi si è già tornati indietro: ciò che non riesce non deve sembrare un abbandono mancato. Un branch
        // che si era spostato insieme può averlo spostato di nuovo l'utente, o eliminato.
        if let Some(error) = went.left_name {
            tracing::warn!(%error, "a branch that had moved too stays where it is");
        }
        let is_back = has_copy || self.is_reapplied().await;
        if is_back
            && let Err(error) = drop_stash(self.turn.git(), self.turn.layout(), self.stash).await
        {
            tracing::warn!(%error, "the local changes are back, but also in a stash");
        }
        Ok(!is_back)
    }

    /// Riprende le modifiche dallo stash, sul commit da cui venivano. Falso se restano lì.
    async fn is_reapplied(&self) -> bool {
        let (git, layout) = (self.turn.git().reader(), self.turn.layout());
        let reapplied = async {
            let (status, stash) = tokio::try_join!(
                read_status(git, layout),
                KnownStash::read(self.turn, self.stash),
            )?;
            let applied = apply_on_top(self.turn, &status, &stash).await?;
            let is_whole = applied.is_whole && applied.outcome == Ok(Rewrite::Done);
            if !is_whole {
                tracing::warn!(outcome = ?applied.outcome, "the local changes do not fit any more");
                applied.take_away(self.turn).await?;
            }
            Ok::<_, OperationError>(is_whole)
        };
        match reapplied.await {
            Ok(is_whole) => is_whole,
            Err(error) => {
                tracing::warn!(%error, "the local changes stay in a stash");
                false
            }
        }
    }
}
