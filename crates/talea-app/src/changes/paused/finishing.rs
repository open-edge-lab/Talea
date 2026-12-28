//! Un'operazione in pausa che è arrivata in fondo.

use talea_core::{OperationError, PausedOperation, References, WorkTreeStatus};
use talea_git::Rewrite;

use super::label::label_of;
use super::stale_files::replace_stale_files;
use super::suspended::Suspended;
use crate::changes::ChangeTurn;
use crate::changes::movers::has_gone_alone;
use crate::changes::moving::{ChangeOutcome, complete};
use crate::changes::parking::{Parked, Restored};
use crate::changes::replaying::other_branches_moved;
use crate::changes::returning::pause_return;
use crate::undo::Inverse;

/// L'operazione non è più in pausa. Se qualcosa è andato storto conta comunque dove si trova il branch:
/// un'interruzione può arrivare a commit già creato, mentre lavora un hook.
pub async fn finish(
    turn: &ChangeTurn,
    suspended: Suspended,
    rewrite: Result<Rewrite, OperationError>,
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
