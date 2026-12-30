//! Operazioni in pausa: si continuano, si salta un commit o si abbandonano.
//!
//! Che cosa è in pausa si legge sempre dal repository: può averla cominciata il terminale, o un Talea
//! chiuso nel frattempo.

mod abandon;
mod announced;
mod choices;
mod finishing;
mod going_back;
mod label;
mod never_started;
mod own_changes;
mod own_commits;
mod retreat;
mod stale_files;
mod step;
mod suspended;
mod unborn;
mod way;

use std::iter;

use talea_core::{
    ChosenFiles, CommitId, ErrorCode, OperationError, PausedOperation, WorkTreeStatus,
};
use talea_git::{
    Arrival, Reach, Rewrite, Stamps, Step, can_follow_folders, find_overwritten, read_paused,
    read_references, read_remaining, read_status, resume,
};
use tokio_util::sync::CancellationToken;

pub use self::abandon::{Abandonment, abandon_paused};
use self::announced::without_announced;
use self::choices::{forget_choices, keep_choices};
use self::finishing::finish;
use self::never_started::{has_left, is_emptied, refuse_never_started};
use self::own_changes::{OwnChanges, changed_twice, left_out_of_commit, recreated, take_out};
use self::retreat::Retreat;
use self::stale_files::replace_stale_files;
use self::suspended::{Suspended, in_the_way, without_submodules};
use self::unborn::at_risk_without_commits;
use super::ChangeTurn;
use super::hidden::keep_hidden;
use super::local_work::ChangedFiles;
use super::loose::LooseChanges;
use super::moving::ChangeOutcome;
use super::obstacles::{or_every_change, refuse_ignored};
use super::returning::finish_return;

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
    if is_emptied(turn, &suspended).await? {
        return Ok(ChangeOutcome::Unchanged);
    }
    advance(turn, suspended, None).await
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
    // In un'allocazione a sé: è grande.
    let skipping = async |suspended| Box::pin(skip(turn, suspended)).await;
    without_announced(turn, paused, skipping).await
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
    if has_left(&suspended) {
        return Ok(ChangeOutcome::Unchanged);
    }
    if let Some(blocked) = suspended.in_the_way() {
        return Ok(blocked);
    }
    let seen = suspended.stamps(turn)?;
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    let own = OwnChanges::read(turn, &suspended.paused, &suspended.status).await?;
    let mut files = changed_twice(&suspended.status);
    files.extend(at_risk_without_commits(turn, &suspended).await?);
    files.extend(recreated(turn, &suspended.status, &own));
    if is_rebase {
        // Un rebase butterebbe via anche queste.
        files.extend(own.names().map(str::to_owned));
    }
    // Anche quelli di cui l'utente ha nascosto le modifiche a git.
    let edited = own.edited.iter().flat_map(ChosenFiles::names);
    files.extend(edited.map(str::to_owned));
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
    let choices = keep_choices(turn, &suspended).await?;
    let own = take_out(turn, own.staged.as_ref()).await?;
    let (git, layout) = (turn.git(), turn.layout());
    // Ciò che si è appena tolto dallo stage è una modifica dell'utente, e se git si ferma va riconosciuta.
    let status = read_status(git.reader(), layout).await;
    let outcome = match status {
        Ok(status) => {
            suspended.status = without_submodules(turn, status);
            advance(turn, suspended, Some(seen)).await
        }
        Err(error) => Err(error.into()),
    };
    if let Some(hidden) = &hidden {
        hidden.try_to_put_back(turn).await;
    }
    let after = read_paused(git.reader(), layout).await?;
    let is_still_there = after.as_ref() == Some(&paused);
    if let Some(stash) = choices.filter(|_| is_still_there) {
        forget_choices(turn, stash).await;
    }
    if after.is_none() || is_still_there {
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

fn leave_out(arrivals: &mut [Arrival], commit: CommitId) {
    for arrival in arrivals {
        if let Arrival::Steps { commits, .. } = arrival {
            commits.retain(|known| *known != commit);
        }
    }
}

/// `skipped` è di quando si sono guardati i file del commit da saltare. Manca se invece lo si conclude.
async fn advance(
    turn: &ChangeTurn,
    suspended: Suspended,
    skipped: Option<Stamps>,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let known = read_references(git.reader(), layout).await?;
    let mut arrivals = read_remaining(git.reader(), layout, &suspended.paused).await;
    if let PausedOperation::Rebase {
        commit: Some(commit),
        ..
    } = &suspended.paused
        && skipped.is_some()
    {
        // Può non averlo nemmeno cominciato, e allora è fra quelli che mancano.
        leave_out(&mut arrivals, *commit);
    }
    if let Some(blocked) = make_way(turn, &suspended.status, &arrivals).await? {
        return Ok(blocked);
    }
    let loose = LooseChanges::keep_known(turn, &suspended.status).await?;
    let retreat = match skipped {
        Some(seen) => {
            let head = suspended.status.head.commit();
            let retreat = Retreat::prepare(turn, &suspended, head, iter::empty(), &[], seen);
            Some(retreat.await?)
        }
        None => None,
    };
    // Di un'unione si registra anche che non cambia nulla.
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    let going_on = if is_rebase && suspended.status.staged.is_empty() {
        Step::Proceed
    } else {
        Step::Continue
    };
    let mut rewrite = {
        let interruption = &turn.repository().interruptible().token;
        match &retreat {
            Some(retreat) => retreat.skip(turn, &suspended.paused, interruption).await,
            None => resume(git, layout, &suspended.paused, going_on, interruption)
                .await
                .map_err(OperationError::from),
        }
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
        let skipped = resume(git, layout, &suspended.paused, Step::Next, &never).await;
        rewrite = skipped.map_err(OperationError::from);
    }
    if matches!(rewrite, Err(_) | Ok(Rewrite::Refused { .. })) {
        loose.put_missing_back(turn).await;
    }
    let after = read_status(git.reader(), layout).await?;
    if after.paused.is_none() {
        let is_concluded = retreat.is_none();
        return finish(turn, suspended, rewrite, &after, &known, is_concluded).await;
    }
    let is_still_there =
        after.paused.as_ref() == Some(&suspended.paused) && after.head == suspended.status.head;
    match &retreat {
        Some(retreat) if is_still_there => retreat.make_up(turn).await,
        // Si può riprovare solo se la cartella è come prima.
        _ if rewrite.is_err() => replace_stale_files(turn, &suspended.status, &after).await?,
        _ => {}
    }
    if rewrite.is_err() && is_still_there {
        // L'utente può aver salvato un file proprio adesso: git si rifiuta, senza dire quale.
        let now = read_status(git.reader(), layout).await?;
        if let Some(blocked) = in_the_way(&suspended.paused, &now) {
            return Ok(blocked);
        }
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
