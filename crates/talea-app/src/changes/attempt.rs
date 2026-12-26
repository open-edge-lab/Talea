//! Comandi che riscrivono molti file, e che possono fermarsi a metà.

use std::fmt::Display;

use talea_core::{ChosenFiles, ErrorCode, Head, OperationError, WorkTreeStatus};
use talea_git::{
    Arrival, Rewrite, SavedStage, forget_leftovers, forget_paused, move_head, point_head,
    read_difference, read_head, read_status, restore_stage, save_stage,
};

use super::ChangeTurn;
use super::half_written::{HalfWritten, LeftStage};
use super::work_return::changed_since;

/// Rifiuta un'operazione se ce n'è un'altra in pausa, o se restano dei conflitti.
pub fn refuse_if_paused(status: &WorkTreeStatus) -> Result<(), OperationError> {
    if status.paused.is_none() && status.conflicted.is_empty() {
        return Ok(());
    }
    Err(OperationError::new(
        ErrorCode::OperationPaused,
        "the paused operation must be completed or abandoned first",
    ))
}

/// Esegue un comando e, se non riesce dopo aver già riscritto qualcosa, rimette tutto com'era.
///
/// Succede per esempio su Windows, quando un altro programma tiene aperto uno dei file. `before` è la
/// cartella prima di cominciare. Chi chiama ha già controllato con `find_overwritten` che i file in
/// arrivo non ne sovrascrivano altri: quelli che si trovano dopo li ha quindi scritti il comando. `rewritten`
/// sono i file che `work` cambia di proposito, oltre a quelli in arrivo.
pub async fn attempt<E>(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    arrivals: &[Arrival],
    rewritten: Option<&ChosenFiles>,
    work: impl Future<Output = Result<Rewrite, E>>,
) -> Result<Rewrite, OperationError>
where
    OperationError: From<E>,
{
    let stage = match before.head.commit() {
        // Di solito non c'è nulla in stage, e allora coincide con l'ultimo commit.
        Some(commit) if before.staged.is_empty() => SavedStage::of_commit(commit),
        _ => save_stage(turn.git(), turn.layout()).await?,
    };
    turn.beware_of(arrivals).await?;
    let mut outcome = work.await.map_err(OperationError::from);
    if let Ok(Rewrite::Unsure { reason }) = outcome {
        let now = read_status(turn.git().reader(), turn.layout()).await?;
        let is_one_step = arrivals.iter().all(|arrival| arrival.commit().is_some());
        let changed = changed_since(&now, before, rewritten)?;
        outcome = if is_half_done(turn, before, &now, changed, is_one_step).await? {
            Err(OperationError::new(ErrorCode::FileNotWritable, reason))
        } else {
            Ok(Rewrite::Done)
        };
    }
    let is_refused = matches!(outcome, Ok(Rewrite::Blocked { .. }));
    if !matches!(outcome, Ok(Rewrite::Done | Rewrite::Conflicts))
        && let Err(problem) = repair(turn, before, arrivals, stage, is_refused).await
    {
        tracing::error!(%problem, "a failed change could not be examined");
    }
    outcome
}

/// Vero se un comando non ha sostituito un file che doveva cambiare: sembra una modifica locale che prima non
/// c'era. Quelli che non doveva toccare li ha salvati l'utente nel frattempo.
///
/// Quali doveva cambiare lo si sa solo se ha fatto un passo solo: applicando più commit, uno può aver tolto un file
/// che alla fine c'è di nuovo.
async fn is_half_done(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    now: &WorkTreeStatus,
    changed: Option<ChosenFiles>,
    is_one_step: bool,
) -> Result<bool, OperationError> {
    let Some(changed) = changed else {
        return Ok(false);
    };
    let (from, to) = match (before.head.commit(), now.head.commit()) {
        // Su un altro branch con gli stessi file: non ce n'erano da cambiare.
        (Some(from), Some(to)) if from == to && now.head != before.head => return Ok(false),
        (Some(from), Some(to)) if from != to && is_one_step => (from, to),
        _ => return Ok(true),
    };
    let moved = read_difference(turn.git().reader(), turn.layout(), from, to).await?;
    Ok(changed.names().any(|name| moved.contains(name)))
}

/// Dopo lo stage, ogni passo si tenta anche se il precedente non è riuscito: conta avvicinarsi il più possibile a
/// prima. `is_refused` è vero se git ha detto quali file glielo impedivano.
async fn repair(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    arrivals: &[Arrival],
    stage: SavedStage,
    is_refused: bool,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let failed = read_status(git.reader(), layout).await?;
    if failed == *before {
        // Il rifiuto è arrivato prima di toccare qualcosa: succede quasi sempre.
        return Ok(());
    }
    let left = LeftStage::read(turn, before, &failed).await;
    if is_refused && left == LeftStage::Untouched && failed.paused == before.paused {
        // Lo stesso, ma intanto l'utente ha salvato qualcosa: può essere proprio ciò che lo ha impedito.
        return Ok(());
    }
    if let Some(paused) = failed.paused.as_ref().filter(|_| before.paused.is_none()) {
        report(forget_paused(git, layout, paused).await);
    }
    // Se un altro programma lo tiene occupato non si possono rimettere nemmeno i file: meglio restare dove si è
    // arrivati, che tornare al branch di prima con i file dell'altro.
    restore_stage(git, layout, stage).await?;
    let head = read_head(git.reader(), layout).await?;
    match (&head, &before.head) {
        (Head::Branch { name, .. }, Head::Branch { name: known, .. }) if name == known => {
            if head != before.head {
                report(move_head(git, layout, &head, before.head.commit()).await);
            }
        }
        _ if head != before.head => report(point_head(git, layout, &before.head).await),
        _ => {}
    }
    if before.paused.is_none() {
        report(forget_leftovers(git, layout).await);
    }
    let half_written = HalfWritten {
        turn,
        before,
        failed: &failed,
        stage: left,
        arrivals,
    };
    report(half_written.put_files_back().await);
    Ok(())
}

fn report<E: Display>(outcome: Result<(), E>) {
    if let Err(problem) = outcome {
        tracing::error!(%problem, "a failed change was not repaired completely");
    }
}
