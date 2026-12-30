//! Operazioni che sembrano in pausa, e a cui manca proprio ciò che dovrebbero registrare.

use std::collections::BTreeSet;

use talea_core::{CommitId, ErrorCode, Head, OperationError, PausedOperation};
use talea_git::{
    foresee_changes, is_already_applied, is_half_abandoned, is_to_be_retried, read_commit,
    read_last_movement,
};

use super::step::Step;
use super::suspended::Suspended;
use super::way::is_with_patches;
use crate::changes::ChangeTurn;
use crate::changes::local_work::parse_all;

/// Rifiuta di concludere un'unione che non ha portato nulla. Succede se un altro programma occupa lo stage proprio
/// mentre Talea viene chiusa: git annuncia l'unione senza aver unito niente. Con il suo commit l'altro branch
/// risulterebbe già dentro, e le sue modifiche non arriverebbero più.
///
/// Lo stesso vale se si chiude mentre abbandona un'operazione, un attimo prima di dimenticarla: i conflitti sembrano
/// risolti, e il resto non c'è.
///
/// Anche `git merge --strategy=ours --no-commit` lascia tutto così, ma di proposito: chi lo vuole lo conclude dal
/// terminale.
pub async fn refuse_never_started(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<(), OperationError> {
    let Suspended { paused, status, .. } = suspended;
    if is_half_abandoned(turn.layout(), paused) {
        let detail = "the operation was being abandoned: some of its files are already gone";
        return Err(OperationError::new(
            ErrorCode::OperationHalfAbandoned,
            detail,
        ));
    }
    let (PausedOperation::Merge { commit, .. }, Some(head)) = (paused, status.head.commit()) else {
        return Ok(());
    };
    if !status.staged.is_empty() {
        return Ok(());
    }
    // Scegliendo sempre la propria versione non resta nulla in stage, ma i conflitti risolti git li ricorda.
    let resolved: BTreeSet<_> = status.resolved.iter().map(|it| it.path.as_str()).collect();
    let foreseen = foresee_changes(turn.git(), turn.layout(), head, *commit).await?;
    let is_lost = if let Some(changes) = foreseen {
        let mut files = changes.files.iter();
        files.any(|name| !resolved.contains(name.as_str()))
            || changes.has_conflicts && resolved.is_empty()
    } else {
        // Le versioni meno recenti di git non lo sanno dire: si guarda un file alla volta.
        let step = Step::Merge(*commit);
        let touched = step.touched(turn).await?;
        let touched = touched.brought.iter().chain(&touched.removed);
        let touched = touched.map(String::as_str);
        let others = parse_all(touched.filter(|name| !resolved.contains(name)))?;
        // In stage c'è l'ultimo commit: dove l'unione avrebbe lasciato proprio quello non manca nulla.
        step.left_among(turn, head, &others).await?.len() < others.len()
    };
    if is_lost {
        let detail = "nothing of the other branch is in the stage: the merge never started";
        return Err(OperationError::new(ErrorCode::MergeNotStarted, detail));
    }
    Ok(())
}

/// Vero se del commit su cui si è fermato un rebase non resta nulla. Succede tenendo solo ciò che è arrivato, o se
/// Talea si chiude mentre lo si abbandona. Andando avanti git lo lascerebbe fuori senza dirlo: è meglio che lo decida
/// l'utente.
pub async fn is_emptied(turn: &ChangeTurn, suspended: &Suspended) -> Result<bool, OperationError> {
    let Suspended { paused, status, .. } = suspended;
    if has_left(suspended) {
        return Ok(true);
    }
    if is_with_patches(turn.layout(), paused) {
        // Git si rifiuterebbe, tranne che per un file messo in stage proprio adesso: ne farebbe un commit.
        return Ok(status.staged.is_empty());
    }
    let PausedOperation::Rebase { commit, .. } = paused else {
        return Ok(false);
    };
    let is_applied = is_already_applied(turn.git().reader(), turn.layout()).await?;
    let Some(commit) = commit.filter(|_| !is_applied && status.staged.is_empty()) else {
        return Ok(false);
    };
    if is_to_be_retried(turn.layout(), commit).await? {
        return Ok(false);
    }
    // Può averlo concluso l'utente dal terminale, con `git commit`. Se git non se ne ricorda, si va avanti come fa lui.
    let last = read_last_movement(turn.git().reader(), turn.layout()).await?;
    let is_step = last.is_some_and(|last| last.is_step_of(paused));
    Ok(is_step && !is_registered(turn, commit, &status.head).await?)
}

/// Vero se l'ultimo commit è proprio lui: lo aveva già registrato Talea, e poi git non è andato avanti.
async fn is_registered(
    turn: &ChangeTurn,
    commit: CommitId,
    head: &Head,
) -> Result<bool, OperationError> {
    let Some(head) = head.commit() else {
        return Ok(false);
    };
    let (git, layout) = (turn.git().reader(), turn.layout());
    let (last, commit) = tokio::try_join!(
        read_commit(git, layout, head),
        read_commit(git, layout, commit)
    )?;
    Ok((last.author, last.subject) == (commit.author, commit.subject))
}

/// Vero se un rebase è rimasto a metà di un abbandono: si è già tornati al branch, e continuando i commit finirebbero
/// lì.
pub fn has_left(suspended: &Suspended) -> bool {
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    is_rebase && matches!(suspended.status.head, Head::Branch { .. })
}
