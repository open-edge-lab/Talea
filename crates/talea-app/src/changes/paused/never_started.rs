//! Unioni che sembrano in pausa, e che non sono mai cominciate.

use talea_core::{ErrorCode, OperationError, PausedOperation};
use talea_git::would_change;

use super::suspended::Suspended;
use crate::changes::ChangeTurn;

/// Rifiuta di concludere un'unione che non ha portato nulla. Succede se un altro programma occupa lo stage proprio mentre
/// Talea viene chiusa: git annuncia l'unione senza aver unito niente. Con il suo commit l'altro branch risulterebbe già
/// dentro, e le sue modifiche non arriverebbero più.
///
/// Anche `git merge --strategy=ours --no-commit` lascia tutto così, ma di proposito: chi lo vuole lo conclude dal
/// terminale.
pub async fn refuse_never_started(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<(), OperationError> {
    let Suspended { paused, status, .. } = suspended;
    let (PausedOperation::Merge { commit, .. }, Some(head)) = (paused, status.head.commit()) else {
        return Ok(());
    };
    // Scegliendo sempre la propria versione non resta nulla in stage, ma i conflitti risolti git li ricorda.
    if !status.staged.is_empty() || !status.resolved.is_empty() {
        return Ok(());
    }
    if would_change(turn.git(), turn.layout(), head, *commit).await? == Some(true) {
        let detail = "nothing of the other branch is in the stage: the merge never started";
        return Err(OperationError::new(ErrorCode::MergeNotStarted, detail));
    }
    Ok(())
}
