//! Operazioni che sembrano in pausa, e a cui manca proprio ciò che dovrebbero registrare.

use talea_core::{ErrorCode, Head, OperationError, PausedOperation};
use talea_git::{is_to_be_retried, read_last_movement, would_change};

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

/// Vero se del commit su cui si è fermato un rebase non resta nulla. Succede tenendo solo ciò che è arrivato, o se Talea si
/// chiude mentre lo si abbandona. Andando avanti git lo lascerebbe fuori senza dirlo: è meglio che lo decida l'utente.
pub async fn is_emptied(turn: &ChangeTurn, suspended: &Suspended) -> Result<bool, OperationError> {
    let Suspended { paused, status, .. } = suspended;
    let PausedOperation::Rebase { commit, .. } = paused else {
        return Ok(false);
    };
    if has_left(suspended) {
        return Ok(true);
    }
    // Fermo per farlo correggere, come con `edit`: è già nel branch.
    let is_applied = turn.layout().git_dir().join("rebase-merge/amend").exists();
    let Some(commit) = commit.filter(|_| !is_applied && status.staged.is_empty()) else {
        return Ok(false);
    };
    if is_to_be_retried(turn.layout(), commit).await? {
        return Ok(false);
    }
    // Può averlo concluso l'utente dal terminale, con `git commit`. Se git non se ne ricorda, si va avanti come fa lui.
    let last = read_last_movement(turn.git().reader(), turn.layout()).await?;
    Ok(last.is_some_and(|last| last.is_step_of(paused)))
}

/// Vero se un rebase è rimasto a metà di un abbandono: si è già tornati al branch, e continuando i commit finirebbero lì.
pub fn has_left(suspended: &Suspended) -> bool {
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    is_rebase && matches!(suspended.status.head, Head::Branch { .. })
}
