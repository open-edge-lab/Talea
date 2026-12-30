//! Comandi che riscrivono molti file, e che possono fermarsi a metà.

use std::fmt::Display;
use std::time::Duration;

use talea_core::{ChosenFiles, ErrorCode, Head, OperationError, WorkTreeStatus};
use talea_git::{
    Arrival, GitError, HeadMover, Rewrite, SavedStage, carry_stage, forget_leftovers,
    forget_paused, move_head, point_head, read_difference, read_last_merged, read_status,
    restore_stage, save_stage, wait_for_stage,
};

use super::ChangeTurn;
use super::half_written::{HalfWritten, LeftStage};
use super::movers::{find_home, has_left_commits_behind};
use super::unregistered::{keep_unregistered, put_back_whole};
use super::work_return::changed_since;

/// Attesa che un altro programma liberi lo stage, quando c'è da rimediare a un comando non riuscito. È più lunga del
/// solito: rinunciare vorrebbe dire lasciare le cose a metà.
pub(super) const TIME_TO_REPAIR: Duration = Duration::from_secs(30);

/// Rifiuta un'operazione se ce n'è un'altra in pausa, o se restano dei conflitti.
pub fn refuse_if_paused(status: &WorkTreeStatus) -> Result<(), OperationError> {
    if status.paused.is_none() && status.conflicted.is_empty() {
        Ok(())
    } else {
        Err(still_paused())
    }
}

pub fn still_paused() -> OperationError {
    let detail = "the paused operation must be completed or abandoned first";
    OperationError::new(ErrorCode::OperationPaused, detail)
}

/// Che cosa farà un comando.
#[derive(Debug, Clone, Copy)]
pub struct Plan<'a> {
    pub arrivals: &'a [Arrival],
    /// File che cambia di proposito, oltre a quelli in arrivo.
    pub rewritten: Option<&'a ChosenFiles>,
    pub mover: &'a HeadMover,
}

/// Esegue un comando e, se non riesce dopo aver già riscritto qualcosa, rimette tutto com'era.
///
/// Succede per esempio su Windows, quando un altro programma tiene aperto uno dei file. `before` è la
/// cartella prima di cominciare. Chi chiama ha già controllato con `find_overwritten` che i file in
/// arrivo non ne sovrascrivano altri: quelli che si trovano dopo li ha quindi scritti il comando.
pub async fn attempt<E>(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    plan: Plan<'_>,
    work: impl Future<Output = Result<Rewrite, E>>,
) -> Result<Rewrite, OperationError>
where
    OperationError: From<E>,
{
    let Plan {
        arrivals,
        rewritten,
        ..
    } = plan;
    let stage = match before.head.commit() {
        // Di solito non c'è nulla in stage, e allora coincide con l'ultimo commit.
        Some(commit) if before.staged.is_empty() => SavedStage::of_commit(commit),
        _ => save_stage(turn.git(), turn.layout()).await?,
    };
    turn.beware_of(arrivals).await?;
    let whole = keep_unregistered(turn, arrivals).await?;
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
    if matches!(outcome, Ok(Rewrite::Done))
        && has_left_commits_behind(turn, &before.head, plan.mover).await
    {
        let detail = "a commit was created in the meantime, and would be left behind";
        outcome = Err(OperationError::new(ErrorCode::FilesChanged, detail));
    }
    let is_refused = matches!(outcome, Ok(Rewrite::Blocked { .. }));
    if !matches!(outcome, Ok(Rewrite::Done | Rewrite::Conflicts)) {
        let repairing = async {
            repair(turn, before, plan, stage, is_refused).await?;
            put_back_whole(turn, &before.head, &whole).await
        };
        if let Err(problem) = repairing.await {
            tracing::error!(%problem, "a failed change could not be examined");
        }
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
    plan: Plan<'_>,
    stage: SavedStage,
    is_refused: bool,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let mut failed = read_status(git.reader(), layout).await?;
    if is_untouched(before, &failed, is_refused) {
        return Ok(());
    }
    if wait_for_stage(layout, Duration::ZERO).await.is_err() {
        // Chi sta creando un commit dal terminale lo tiene occupato finché non ha finito: solo allora si sa dove si è.
        report(wait_for_stage(layout, TIME_TO_REPAIR).await);
        failed = read_status(git.reader(), layout).await?;
        if is_untouched(before, &failed, is_refused) {
            return Ok(());
        }
    }
    let left = LeftStage::compare(before, &failed);
    let home = find_home(turn, &before.head, &failed.head, plan.mover, plan.arrivals);
    let Some(home) = home.await else {
        tracing::warn!("somebody else may have moved the head: it stays where it is");
        return Ok(());
    };
    let is_elsewhere = home.commit() != before.head.commit();
    let is_same_stage =
        left == LeftStage::Untouched && failed.conflicted == before.conflicted && !is_elsewhere;
    // Da leggere prima che git se ne dimentichi. Anche riprendendo uno stash dal terminale git scrive lì, e allora ci
    // sono le modifiche dell'utente.
    let is_intact = left == LeftStage::Changed && failed.stash_count == before.stash_count;
    let merged = if is_intact {
        read_last_merged(git.reader(), layout).await
    } else {
        None
    };
    // Anche un'unione che non è cominciata sembra in pausa: va dimenticata pure se un altro programma occupa lo stage.
    if !is_same_stage {
        put_stage_back(turn, before, &home, stage).await?;
    }
    if let Some(paused) = failed.paused.as_ref().filter(|_| before.paused.is_none()) {
        report(forget_paused(git, layout, paused).await);
    }
    match (&failed.head, &home) {
        (from, to) if from == to => {}
        (Head::Branch { name, .. }, Head::Branch { name: known, .. }) if name == known => {
            report(move_head(git, layout, &failed.head, home.commit()).await);
        }
        _ => report(point_head(git, layout, &home).await),
    }
    if before.paused.is_none() {
        report(forget_leftovers(git, layout).await);
    }
    let half_written = HalfWritten {
        turn,
        before,
        failed: &failed,
        home: &home,
        stage: left,
        arrivals: plan.arrivals,
        merged: merged.as_deref(),
    };
    half_written.put_files_back().await
}

/// Vero se un comando non riuscito non ha cambiato nulla: succede quasi sempre.
fn is_untouched(before: &WorkTreeStatus, failed: &WorkTreeStatus, is_refused: bool) -> bool {
    // Se git ha detto quali file glielo impedivano può averne appena salvato uno l'utente.
    let is_only_saved = is_refused
        && LeftStage::compare(before, failed) == LeftStage::Untouched
        && failed.paused == before.paused;
    failed == before || is_only_saved
}

/// Rimette lo stage com'era, nel commit in cui si torna.
///
/// Se un altro programma lo tiene occupato non si possono rimettere nemmeno i file: meglio restare dove si è arrivati,
/// che tornare al branch di prima con i file dell'altro.
async fn put_stage_back(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    home: &Head,
    stage: SavedStage,
) -> Result<(), GitError> {
    let (git, layout) = (turn.git(), turn.layout());
    report(wait_for_stage(layout, TIME_TO_REPAIR).await);
    let moved = before.head.commit().zip(home.commit());
    match moved.filter(|(known, start)| known != start) {
        None => restore_stage(git, layout, stage).await,
        Some((_, start)) if before.staged.is_empty() => {
            restore_stage(git, layout, SavedStage::of_commit(start)).await
        }
        Some((known, start)) => {
            restore_stage(git, layout, stage).await?;
            let Err(error) = carry_stage(git, layout, known, start).await else {
                return Ok(());
            };
            // Dello stesso file ce n'è una versione in stage, e un'altra nel commit arrivato intanto. Conta tornare a
            // quel commit, che resterebbe senza branch: ciò che era in stage nei file c'è ancora.
            tracing::warn!(%error, "the stage is the one of a commit created in the meantime");
            restore_stage(git, layout, SavedStage::of_commit(start)).await
        }
    }
}

fn report<E: Display>(outcome: Result<(), E>) {
    if let Err(problem) = outcome {
        tracing::error!(%problem, "a failed change was not repaired completely");
    }
}
