//! Un'operazione in pausa che è arrivata in fondo.

use talea_core::{Head, OperationError, PausedOperation, References, WorkTreeStatus};
use talea_git::{GitError, Rewrite, read_changed_names, read_first_created, read_words};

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
    let is_told = matches!(rewrite, Ok(Rewrite::Done));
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
        words,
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
    // Se git non dice di averla conclusa lui può averlo fatto qualcun altro. Un rebase dice già da sé chi ha creato i
    // suoi commit.
    let has_other_words = !is_told
        && is_concluded
        && is_one_commit(&paused)
        && says_something_else(turn, &paused, (&status.head, after), words).await;
    let has_more = is_concluded && has_taken_more(turn, &paused, &status, after).await;
    let start = match start.filter(|start| start.commit().is_some()) {
        Some(start)
            if !has_more && !has_other_words && has_gone_alone(turn, &paused, &start).await =>
        {
            start
        }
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

/// Vero se nel commit che ha concluso l'operazione c'è anche un file che poco prima non era in stage. Può avercelo
/// messo l'utente proprio in quell'istante: tornando indietro sparirebbe, e non saprebbe nemmeno che era finito lì.
async fn has_taken_more(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    before: &WorkTreeStatus,
    after: &Head,
) -> bool {
    let staged = only_staged(before);
    let staged = ChangedFiles::of(&staged).tracked;
    let (Some(head), Some(after)) = (before.head.commit(), after.commit()) else {
        return false;
    };
    if staged.is_empty() && !matches!(paused, PausedOperation::Merge { .. }) {
        // Non c'era nulla da registrare. Se è arrivato proprio adesso, git si è rifiutato di andare avanti.
        return false;
    }
    let (git, layout) = (turn.git().reader(), turn.layout());
    let found = async {
        let Some(first) = read_first_created(git, layout, head, after).await? else {
            return Ok(false);
        };
        let names = read_changed_names(git, layout, head, first).await?;
        Ok::<_, GitError>(names.iter().any(|name| !staged.contains(name.as_str())))
    };
    found.await.unwrap_or_else(|error| {
        tracing::warn!(%error, "the files of a new commit are unknown");
        true
    })
}

/// Vero se si conclude con un commit solo, e che cosa dice lo propone git.
fn is_one_commit(paused: &PausedOperation) -> bool {
    matches!(
        paused,
        PausedOperation::Merge { .. }
            | PausedOperation::CherryPick {
                commit: Some(_),
                ..
            }
            | PausedOperation::Revert {
                commit: Some(_),
                ..
            }
    )
}

/// Vero se il commit che ha concluso l'operazione non dice ciò che proponeva git. Dal terminale la si può concludere un
/// attimo prima di Talea, con parole proprie: tornando indietro sparirebbero. Nel dubbio sì.
async fn says_something_else(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    (before, after): (&Head, &Head),
    proposed: Option<String>,
) -> bool {
    let (Some(before), Some(after)) = (before.commit(), after.commit()) else {
        return false;
    };
    let (git, layout) = (turn.git().reader(), turn.layout());
    let found = async {
        let Some(first) = read_first_created(git, layout, before, after).await? else {
            return Ok(false);
        };
        let said = read_words(git, layout, first).await?;
        if proposed.as_ref() == Some(&said) {
            return Ok(false);
        }
        // Una copia può avere delle righe con `#`: nella proposta sembrano commenti.
        Ok::<_, GitError>(match paused {
            PausedOperation::CherryPick {
                commit: Some(copied),
                ..
            } => read_words(git, layout, *copied).await? != said,
            _ => true,
        })
    };
    found.await.unwrap_or(true)
}
