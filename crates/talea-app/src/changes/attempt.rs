//! Comandi che riscrivono molti file, e che possono fermarsi a metà.

use std::collections::BTreeSet;
use std::fmt::Display;

use talea_core::{ErrorCode, Head, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Arrival, Rewrite, SavedStage, find_overwritten, forget_leftovers, forget_paused, move_head,
    point_head, read_head, read_status, remove_files, restore_from_stage, restore_stage,
    save_stage, written_from,
};

use super::ChangeTurn;
use super::local_work::{choose, parse_all};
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
/// arrivo non ne sovrascrivano altri: quelli che si trovano dopo li ha quindi scritti il comando.
pub async fn attempt<E>(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    arrivals: &[Arrival],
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
    turn.beware_of_hooks(arrivals).await?;
    let mut outcome = work.await.map_err(OperationError::from);
    turn.is_still_trusted().await?;
    if let Ok(Rewrite::Unsure { reason }) = outcome {
        let now = read_status(turn.git().reader(), turn.layout()).await?;
        // Un file non sostituito sembra una modifica locale che prima non c'era.
        outcome = if changed_since(&now, before, None)?.is_none() {
            Ok(Rewrite::Done)
        } else {
            Err(OperationError::new(ErrorCode::FileNotWritable, reason))
        };
    }
    if !matches!(outcome, Ok(Rewrite::Done | Rewrite::Conflicts))
        && let Err(problem) = repair(turn, before, arrivals, stage).await
    {
        tracing::error!(%problem, "a failed change could not be examined");
    }
    outcome
}

/// Ogni passo si tenta anche se il precedente non è riuscito: conta avvicinarsi il più possibile a prima.
async fn repair(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    arrivals: &[Arrival],
    stage: SavedStage,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let now = read_status(git.reader(), layout).await?;
    if now == *before {
        // Il rifiuto è arrivato prima di toccare qualcosa: succede quasi sempre.
        return Ok(());
    }
    if let Some(paused) = now.paused.filter(|_| before.paused.is_none()) {
        report(forget_paused(git, layout, &paused).await);
    }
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
    report(restore_stage(git, layout, stage).await);
    if before.paused.is_none() {
        report(forget_leftovers(git, layout).await);
    }
    // Ora ogni differenza dipende dai file: quelle che prima non c'erano le ha lasciate il comando.
    let now = read_status(git.reader(), layout).await?;
    let known: BTreeSet<_> = before.unstaged.iter().map(|file| &file.path).collect();
    let changed = now.unstaged.iter().map(|file| &file.path);
    let changed = changed.filter(|path| !known.contains(path));
    if let Some(changed) = choose(changed.map(String::as_str))? {
        report(restore_from_stage(git, layout, &changed).await);
    }
    let written = find_overwritten(git.reader(), layout, arrivals).await?;
    let written = parse_all(written.iter().map(String::as_str))?;
    report(remove_arrived(turn, arrivals, written).await);
    Ok(())
}

/// Toglie i file portati da un comando che poi si è fermato. Se il contenuto non è quello che doveva
/// arrivare può averlo scritto qualcun altro nello stesso momento: allora finiscono nel cestino.
async fn remove_arrived(
    turn: &ChangeTurn,
    arrivals: &[Arrival],
    mut written: Vec<RepositoryPath>,
) -> Result<(), OperationError> {
    let layout = turn.layout();
    for commit in arrivals.iter().filter_map(Arrival::commit) {
        let expected = written_from(turn.git(), layout, &commit, written.clone()).await?;
        remove_files(layout, &expected)?;
        written.retain(|path| !expected.contains(path));
    }
    if written.is_empty() {
        return Ok(());
    }
    let files = written.iter().map(|path| layout.root().join(path.as_str()));
    turn.trash().take(layout.root(), files.collect()).await
}

fn report<E: Display>(outcome: Result<(), E>) {
    if let Err(problem) = outcome {
        tracing::error!(%problem, "a failed change was not repaired completely");
    }
}
