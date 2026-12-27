//! Operazioni in pausa: si continuano, si salta un commit o si abbandonano.
//!
//! Che cosa è in pausa si legge sempre dal repository: può averla cominciata il terminale, o un Talea
//! chiuso nel frattempo.

mod abandon;
mod announced;
mod label;
mod never_started;
mod own_changes;
mod retreat;
mod stale_files;
mod step;
mod suspended;

use std::iter;

use talea_core::{ErrorCode, OperationError, PausedOperation, References, WorkTreeStatus};
use talea_git::{
    Arrival, GitError, Reach, Rewrite, Step, can_follow_folders, find_overwritten, read_paused,
    read_references, read_remaining, read_status, resume,
};
use tokio_util::sync::CancellationToken;

pub use self::abandon::{Abandonment, abandon_paused};
use self::announced::without_announced;
use self::label::label_of;
use self::never_started::refuse_never_started;
use self::own_changes::{OwnChanges, changed_twice, left_out_of_commit, recreated, take_out};
use self::retreat::Retreat;
use self::stale_files::replace_stale_files;
use self::suspended::{Suspended, without_submodules};
use super::ChangeTurn;
use super::hidden::keep_hidden;
use super::local_work::ChangedFiles;
use super::loose::LooseChanges;
use super::movers::has_gone_alone;
use super::moving::{ChangeOutcome, complete, or_every_change, refuse_ignored};
use super::parking::{Parked, Restored};
use super::replaying::other_branches_moved;
use super::returning::{finish_return, pause_return};
use crate::undo::Inverse;

/// Registra ciò che è stato risolto e va avanti. Un rebase può fermarsi di nuovo al commit successivo.
pub async fn continue_paused(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<ChangeOutcome, OperationError> {
    if let PausedOperation::WorkReturn { stash } = paused {
        return finish_return(turn, *stash).await;
    }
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
    refuse_never_started(turn, &suspended).await?;
    advance(turn, suspended, Step::Continue).await
}

/// Lascia perdere il commit su cui l'operazione si è fermata e passa al successivo. Le altre modifiche
/// dell'utente restano.
pub async fn skip_paused(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<ChangeOutcome, OperationError> {
    if matches!(paused, PausedOperation::WorkReturn { .. }) {
        return Err(nothing_to_skip());
    }
    without_announced(turn, paused, async |suspended| skip(turn, suspended).await).await
}

fn nothing_to_skip() -> OperationError {
    let detail = "there are no commits to skip";
    OperationError::new(ErrorCode::NothingPaused, detail)
}

async fn skip(
    turn: &ChangeTurn,
    mut suspended: Suspended,
) -> Result<ChangeOutcome, OperationError> {
    let paused = suspended.paused.clone();
    if matches!(suspended.paused, PausedOperation::Merge { .. }) {
        return Err(nothing_to_skip());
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
    let (git, layout) = (turn.git(), turn.layout());
    // Ciò che si è appena tolto dallo stage è una modifica dell'utente, e se git si ferma va riconosciuta.
    let status = read_status(git.reader(), layout).await;
    let outcome = match status {
        Ok(status) => {
            suspended.status = without_submodules(turn, status);
            advance(turn, suspended, Step::Skip).await
        }
        Err(error) => Err(error.into()),
    };
    if let Some(hidden) = &hidden {
        hidden.try_to_put_back(turn).await;
    }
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
    let retreat = match step {
        Step::Skip => {
            let head = suspended.status.head.commit();
            Some(Retreat::prepare(turn, head, iter::empty()).await?)
        }
        _ => None,
    };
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
    let is_still_there =
        after.paused.as_ref() == Some(&suspended.paused) && after.head == suspended.status.head;
    match &retreat {
        Some(retreat) if is_still_there => retreat.make_up(turn, &rewrite).await,
        // Si può riprovare solo se la cartella è come prima.
        _ if rewrite.is_err() => replace_stale_files(turn, &suspended.status, &after).await?,
        _ => {}
    }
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
    let start = match start.filter(|start| start.commit().is_some()) {
        Some(start) if has_gone_alone(turn, &paused, &start).await => start,
        // Git non ricorda da dove era partita, non c'era nessun commit, o ci sono anche quelli di qualcun altro: non si può
        // annullare.
        _ => {
            let Some(parked) = parked else {
                return Ok(ChangeOutcome::DONE);
            };
            return Ok(match parked.restore(turn).await? {
                Restored::Back { .. } => ChangeOutcome::DONE,
                Restored::Stashed { .. } => ChangeOutcome::done(true),
                Restored::ToChoose(returned) => {
                    pause_return(turn, None, *returned).await?;
                    ChangeOutcome::Conflicts
                }
            });
        }
    };
    let label = label_of(turn, &paused, after, known).await?;
    let mut actions = vec![Inverse::GoBack {
        from: after.clone(),
        to: start,
    }];
    if matches!(paused, PausedOperation::Rebase { .. }) {
        actions.extend(other_branches_moved(turn, known, after).await?);
    }
    complete(turn, Some((label, actions)), parked).await
}
