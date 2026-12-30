//! Un'operazione in pausa che è arrivata in fondo.

use std::collections::BTreeSet;

use talea_core::{CommitId, Head, OperationError, PausedOperation, References, WorkTreeStatus};
use talea_git::{GitError, Rewrite, read_changed_names, read_commit, read_first_created};

use super::label::label_of;
use super::own_changes::only_staged;
use super::stale_files::replace_stale_files;
use super::suspended::Suspended;
use crate::changes::ChangeTurn;
use crate::changes::conflicts::forget_conflicts;
use crate::changes::local_work::ChangedFiles;
use crate::changes::movers::has_gone_alone;
use crate::changes::moving::{ChangeOutcome, complete};
use crate::changes::parking::{Parked, Restored};
use crate::changes::replaying::other_branches_moved;
use crate::changes::returning::pause_return;
use crate::undo::Inverse;

/// L'operazione non è più in pausa. Se qualcosa è andato storto conta comunque dove si trova il branch:
/// un'interruzione può arrivare a commit già creato, mentre lavora un hook.
///
/// `is_concluded` è falso se il commit su cui ci si era fermati è stato saltato.
pub async fn finish(
    turn: &ChangeTurn,
    suspended: Suspended,
    rewrite: Result<Rewrite, OperationError>,
    after: &WorkTreeStatus,
    known: &References,
    is_concluded: bool,
) -> Result<ChangeOutcome, OperationError> {
    let rewrite = match rewrite {
        Ok(Rewrite::Done) => Ok(()),
        other => {
            replace_stale_files(turn, &suspended.status, after).await?;
            other.map(drop)
        }
    };
    forget_conflicts(turn);
    let parked = Parked::take_waiting(turn, &suspended.paused).await?;
    let Suspended {
        paused,
        start,
        status,
    } = suspended;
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
    let has_more = has_taken_more(turn, &paused, &status, after, is_concluded).await;
    let start = match start.filter(|start| start.commit().is_some()) {
        Some(start) if !has_more && has_gone_alone(turn, &paused, &start).await => start,
        // Git non ricorda da dove era partita, non c'era nessun commit, o c'è anche il lavoro di qualcun altro: non si
        // può annullare.
        _ => {
            let Some(parked) = parked else {
                return Ok(ChangeOutcome::done(turn, false).await);
            };
            let surroundings = parked.look_around(turn).await;
            return Ok(match parked.restore(turn, surroundings).await? {
                Restored::Back { .. } => ChangeOutcome::done(turn, false).await,
                Restored::Stashed { .. } => ChangeOutcome::done(turn, true).await,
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
    let returning = match parked {
        Some(parked) => {
            let surroundings = parked.look_around(turn).await;
            Some((parked, surroundings))
        }
        None => None,
    };
    // In un'allocazione a sé: è grande.
    Box::pin(complete(turn, Some((label, actions)), returning)).await
}

/// Vero se in uno dei commit appena creati c'è anche un file che poco prima non era in stage. Può avercelo messo
/// l'utente proprio in quell'istante: tornando indietro sparirebbe, e non saprebbe nemmeno che era finito lì.
async fn has_taken_more(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    before: &WorkTreeStatus,
    after: &Head,
    is_concluded: bool,
) -> bool {
    let (Some(head), Some(after)) = (before.head.commit(), after.commit()) else {
        return false;
    };
    let staged = only_staged(before);
    let staged = ChangedFiles::of(&staged).tracked;
    let is_merge = matches!(paused, PausedOperation::Merge { .. });
    let found = if is_merge || is_concluded && !staged.is_empty() {
        has_other_files(turn, (head, after), &staged).await
    } else {
        // Non c'era nulla da registrare: il primo commit che segue è uno di quelli che mancavano.
        is_there_again(turn, paused, (head, after)).await
    };
    found.unwrap_or_else(|error| {
        tracing::warn!(%error, "the files of a new commit are unknown");
        true
    })
}

/// Vero se il primo dei commit creati cambia anche altri file.
async fn has_other_files(
    turn: &ChangeTurn,
    (head, after): (CommitId, CommitId),
    known: &BTreeSet<&str>,
) -> Result<bool, GitError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let Some(first) = read_first_created(git, layout, head, after).await? else {
        return Ok(false);
    };
    let names = read_changed_names(git, layout, head, first).await?;
    Ok(names.iter().any(|name| !known.contains(name.as_str())))
}

/// Vero se il primo dei commit creati è quello su cui un rebase si era fermato, e che non doveva nascere: git lo crea
/// solo se in quell'istante qualcuno ha messo in stage qualcosa, e dentro c'è quello.
async fn is_there_again(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    (head, after): (CommitId, CommitId),
) -> Result<bool, GitError> {
    let PausedOperation::Rebase {
        commit: Some(stopped),
        ..
    } = paused
    else {
        return Ok(false);
    };
    let (git, layout) = (turn.git().reader(), turn.layout());
    let Some(first) = read_first_created(git, layout, head, after).await? else {
        return Ok(false);
    };
    let (first, stopped) = tokio::try_join!(
        read_commit(git, layout, first),
        read_commit(git, layout, *stopped),
    )?;
    Ok((first.author, first.subject) == (stopped.author, stopped.subject))
}
