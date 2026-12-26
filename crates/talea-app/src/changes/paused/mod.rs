//! Operazioni in pausa: si continuano, si salta un commit o si abbandonano.
//!
//! Che cosa è in pausa si legge sempre dal repository: può averla cominciata il terminale, o un Talea
//! chiuso nel frattempo.

mod abandon;
mod announced;
mod label;
mod own_changes;
mod stale_files;

use std::collections::BTreeSet;

use talea_core::{
    ErrorCode, FileChange, Head, OperationError, PausedOperation, References, RepositoryPath,
    WorkTreeStatus,
};
use talea_git::{
    Arrival, GitError, Reach, Rewrite, Step, can_follow_folders, find_overwritten, is_repository,
    read_paused, read_references, read_remaining, read_start, read_status, resume,
};
use tokio_util::sync::CancellationToken;

pub use self::abandon::{Abandonment, abandon_paused};
use self::announced::without_announced;
use self::label::label_of;
use self::own_changes::{
    OwnChanges, changed_twice, keep_hidden, left_out_of_commit, recreated, take_out,
};
use self::stale_files::replace_stale_files;
use super::ChangeTurn;
use super::local_work::ChangedFiles;
use super::loose::LooseChanges;
use super::moving::{ChangeOutcome, complete, or_every_change, refuse_ignored};
use super::parking::Parked;
use super::replaying::other_branches_moved;
use crate::undo::Inverse;

/// Operazione in pausa, e da dove era partita.
struct Suspended {
    paused: PausedOperation,
    /// Manca se git non lo ricorda.
    start: Option<Head>,
    status: WorkTreeStatus,
}

impl Suspended {
    /// `expected` è ciò che l'utente vede: se nel frattempo si è passati ad altro, la sua scelta non vale più.
    async fn read(turn: &ChangeTurn, expected: &PausedOperation) -> Result<Self, OperationError> {
        let mut status = read_status(turn.git().reader(), turn.layout()).await?;
        let paused = status.paused.clone().ok_or_else(|| {
            let detail = "there is no paused operation";
            OperationError::new(ErrorCode::NothingPaused, detail)
        })?;
        if paused != *expected {
            let detail = format!("the paused operation is now {paused:?}");
            return Err(OperationError::new(ErrorCode::FilesChanged, detail));
        }
        let start = read_start(turn.layout(), &paused, &status.head).await;
        // Un submodule resta sul commit dov'era, e allora sembra modificato. Git va avanti lo stesso.
        let root = turn.layout().root();
        let is_file = |file: &FileChange| {
            let path = RepositoryPath::parse(file.path.as_str());
            path.is_none_or(|path| !is_repository(root, &path))
        };
        status.unstaged.retain(is_file);
        Ok(Self {
            paused,
            start,
            status,
        })
    }

    /// Modifiche che impediscono a un rebase di andare avanti. Git si rifiuta senza dire quali sono, o
    /// saltando un commit le butta via.
    fn in_the_way(&self) -> Option<ChangeOutcome> {
        let PausedOperation::Rebase { commit, .. } = &self.paused else {
            return None;
        };
        // Fra un commit e l'altro ciò che è in stage non appartiene a nessuno dei due: ne serve uno suo.
        let staged = self.status.staged.iter().filter(|_| commit.is_none());
        let files = self.status.unstaged.iter().chain(staged);
        let files: BTreeSet<_> = files.map(|file| file.path.clone()).collect();
        let files = files.into_iter().collect::<Vec<_>>();
        (!files.is_empty()).then_some(ChangeOutcome::Blocked { files })
    }
}

/// Registra ciò che è stato risolto e va avanti. Un rebase può fermarsi di nuovo al commit successivo.
pub async fn continue_paused(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<ChangeOutcome, OperationError> {
    let suspended = Suspended::read(turn, paused).await?;
    if !suspended.status.conflicted.is_empty() {
        let detail = "some files are still in conflict";
        return Err(OperationError::new(ErrorCode::ConflictsLeft, detail));
    }
    if let Some(blocked) = suspended.in_the_way() {
        return Ok(blocked);
    }
    let files = left_out_of_commit(turn, &suspended.paused, &suspended.status).await?;
    if !files.is_empty() {
        return Ok(ChangeOutcome::Blocked { files });
    }
    advance(turn, suspended, Step::Continue).await
}

/// Lascia perdere il commit su cui l'operazione si è fermata e passa al successivo. Le altre modifiche
/// dell'utente restano.
pub async fn skip_paused(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<ChangeOutcome, OperationError> {
    without_announced(turn, paused, async |suspended| skip(turn, suspended).await).await
}

async fn skip(turn: &ChangeTurn, suspended: Suspended) -> Result<ChangeOutcome, OperationError> {
    let paused = suspended.paused.clone();
    if matches!(suspended.paused, PausedOperation::Merge { .. }) {
        let detail = "a merge has no commits to skip";
        return Err(OperationError::new(ErrorCode::NothingPaused, detail));
    }
    if let Some(blocked) = suspended.in_the_way() {
        return Ok(blocked);
    }
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    let own = OwnChanges::read(turn, &suspended.paused, &suspended.status).await?;
    let mut files = changed_twice(&suspended.status);
    files.extend(recreated(turn, &suspended.status, &own));
    if is_rebase {
        // Un rebase butterebbe via anche queste.
        files.extend(own.names().map(str::to_owned));
    }
    if !files.is_empty() {
        let files = files.into_iter().collect();
        return Ok(ChangeOutcome::Blocked { files });
    }
    // Saltando, i file di questo commit tornano com'erano prima: può averlo applicato chi ha preparato il
    // repository.
    let returning = ChangedFiles::of(&suspended.status).all();
    turn.git().beware_of_files(returning, Reach::ManyCommands)?;
    let hidden = if is_rebase {
        keep_hidden(turn).await?
    } else {
        None
    };
    let own = take_out(turn, own.staged.as_ref()).await?;
    let outcome = advance(turn, suspended, Step::Skip).await;
    if let Some(hidden) = &hidden {
        hidden.try_to_put_back(turn).await;
    }
    let (git, layout) = (turn.git(), turn.layout());
    let after = read_paused(git.reader(), layout).await?;
    if after.is_none() || after.as_ref() == Some(&paused) {
        // Ciò che era in stage ci torna. Non sul commit successivo: finirebbe lì dentro.
        own.restore(git, layout).await?;
    }
    outcome
}

/// Controlla i file che i commit successivi porteranno: come all'inizio, non devono coprirne altri.
async fn make_way(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    arrivals: &[Arrival],
) -> Result<Option<ChangeOutcome>, OperationError> {
    if arrivals.is_empty() {
        return Ok(None);
    }
    let (git, layout) = (turn.git(), turn.layout());
    let (in_the_way, can_follow) = tokio::join!(
        find_overwritten(git.reader(), layout, arrivals),
        can_follow_folders(git.reader(), layout, arrivals),
    );
    let files = in_the_way?;
    refuse_ignored(&files, status)?;
    if !files.is_empty() {
        return Ok(Some(ChangeOutcome::Blocked { files }));
    }
    if matches!(can_follow, Ok(true)) {
        git.follow_folders();
    }
    turn.beware_of(arrivals).await?;
    Ok(None)
}

async fn advance(
    turn: &ChangeTurn,
    suspended: Suspended,
    step: Step,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let known = read_references(git.reader(), layout).await?;
    let arrivals = read_remaining(git.reader(), layout, &suspended.paused).await;
    if let Some(blocked) = make_way(turn, &suspended.status, &arrivals).await? {
        return Ok(blocked);
    }
    let loose = LooseChanges::keep_known(turn, &suspended.status).await?;
    let mut rewrite = {
        let interruption = turn.repository().interruptible();
        resume(git, layout, &suspended.paused, step, &interruption.token).await
    };
    let is_picking = matches!(
        suspended.paused,
        PausedOperation::CherryPick { .. } | PausedOperation::Revert { .. }
    );
    if matches!(rewrite, Ok(Rewrite::Nothing))
        && is_picking
        && read_paused(git.reader(), layout).await?.as_ref() == Some(&suspended.paused)
    {
        // Risolto tenendo tutto com'era: il commit sarebbe vuoto, e git aspetta che lo si salti.
        let never = CancellationToken::new();
        rewrite = resume(git, layout, &suspended.paused, Step::Skip, &never).await;
    }
    if matches!(rewrite, Err(_) | Ok(Rewrite::Refused { .. })) {
        loose.put_missing_back(turn).await;
    }
    let after = read_status(git.reader(), layout).await?;
    if after.paused.is_none() {
        return finish(turn, suspended, rewrite, &after, &known).await;
    }
    if rewrite.is_err() {
        // Si può riprovare solo se la cartella è come prima.
        replace_stale_files(turn, &suspended.status, &after).await?;
    }
    let is_still_there =
        after.paused.as_ref() == Some(&suspended.paused) && after.head == suspended.status.head;
    Ok(match rewrite? {
        Rewrite::Refused { output } => ChangeOutcome::Refused { output },
        Rewrite::Blocked { files } => ChangeOutcome::Blocked {
            files: or_every_change(files, &after),
        },
        // Non è rimasto nulla da registrare, e decide l'utente se saltare il commit.
        Rewrite::Nothing if is_still_there => ChangeOutcome::Unchanged,
        _ if after.conflicted.is_empty() => ChangeOutcome::Paused,
        _ => ChangeOutcome::Conflicts,
    })
}

/// L'operazione non è più in pausa. Se qualcosa è andato storto conta comunque dove si trova il branch:
/// un'interruzione può arrivare a commit già creato, mentre lavora un hook.
async fn finish(
    turn: &ChangeTurn,
    suspended: Suspended,
    rewrite: Result<Rewrite, GitError>,
    after: &WorkTreeStatus,
    known: &References,
) -> Result<ChangeOutcome, OperationError> {
    let rewrite = match rewrite {
        Ok(Rewrite::Done) => Ok(()),
        other => {
            replace_stale_files(turn, &suspended.status, after).await?;
            other.map(drop)
        }
    };
    turn.journal().forget_conflicts();
    let parked = Parked::take_waiting(turn, &suspended.paused).await?;
    let Suspended { paused, start, .. } = suspended;
    let after = &after.head;
    if start.as_ref() == Some(after) {
        if let Some(parked) = parked {
            parked.give_back(turn).await?;
        }
        rewrite?;
        return Ok(ChangeOutcome::Unchanged);
    }
    if let Err(error) = rewrite {
        tracing::warn!(%error, "the operation was completed, but git complained");
    }
    let Some(start) = start.filter(|start| start.commit().is_some()) else {
        // Git non ricorda da dove era partita, o non c'era nessun commit: non si può annullare.
        let restored = match parked {
            Some(parked) => Some(parked.restore(turn).await?),
            None => None,
        };
        let is_work_stashed = restored.is_some_and(|restored| restored.is_work_stashed);
        return Ok(ChangeOutcome::done(is_work_stashed));
    };
    let label = label_of(turn, &paused, after, known).await?;
    let mut actions = vec![Inverse::GoBack {
        from: after.clone(),
        to: start,
    }];
    if matches!(paused, PausedOperation::Rebase { .. }) {
        actions.extend(other_branches_moved(turn, known, after).await?);
    }
    complete(turn, label, actions, parked).await
}
