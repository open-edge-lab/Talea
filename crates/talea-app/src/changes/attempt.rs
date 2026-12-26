//! Comandi che riscrivono molti file, e che possono fermarsi a metà.

use std::collections::BTreeSet;

use talea_core::{ErrorCode, Head, OperationError, WorkTreeStatus};
use talea_git::{
    GitError, SavedStage, files_in_commit, move_head, point_head, read_head, read_status,
    remove_files, restore_from_stage, restore_stage, save_stage,
};

use super::ChangeTurn;
use super::local_work::choose;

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

/// Esegue un comando e, se fallisce dopo aver già riscritto qualcosa, rimette tutto com'era.
///
/// Succede per esempio su Windows, quando un altro programma tiene aperto uno dei file. `target` è il
/// commit da cui arrivano i file nuovi, `before` la cartella prima di cominciare.
pub async fn attempt<T>(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    target: &str,
    work: impl Future<Output = Result<T, GitError>>,
) -> Result<T, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let stage = match before.head.commit() {
        // Di solito non c'è nulla in stage, e allora coincide con l'ultimo commit.
        Some(commit) if before.staged.is_empty() => SavedStage::of_commit(commit),
        _ => save_stage(git, layout).await?,
    };
    let error = match work.await {
        Ok(value) => return Ok(value),
        Err(error) => error,
    };
    if let Err(problem) = repair(turn, before, target, stage).await {
        tracing::error!(%problem, "a failed change could not be repaired");
    }
    Err(error.into())
}

async fn repair(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    target: &str,
    stage: SavedStage,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let now = read_status(git.reader(), layout).await?;
    if now == *before {
        // Il rifiuto è arrivato prima di toccare qualcosa: succede quasi sempre.
        return Ok(());
    }
    let head = read_head(git.reader(), layout).await?;
    match (&head, &before.head) {
        (Head::Branch { name, .. }, Head::Branch { name: known, .. }) if name == known => {
            if head != before.head {
                move_head(git, layout, &head, before.head.commit()).await?;
            }
        }
        _ if head != before.head => point_head(git, layout, &before.head).await?,
        _ => {}
    }
    restore_stage(git, layout, stage).await?;
    // Ora ogni differenza dipende dai file: quelle che prima non c'erano le ha lasciate il comando.
    let now = read_status(git.reader(), layout).await?;
    let known: BTreeSet<_> = before.unstaged.iter().map(|file| &file.path).collect();
    let changed = now.unstaged.iter().map(|file| &file.path);
    let changed = changed.filter(|path| !known.contains(path));
    if let Some(changed) = choose(changed.map(String::as_str))? {
        restore_from_stage(git, layout, &changed).await?;
    }
    let known: BTreeSet<_> = before.untracked.iter().collect();
    let new = now.untracked.iter().filter(|path| !known.contains(path));
    if let Some(new) = choose(new.map(String::as_str))? {
        // Solo quelli che ha scritto git: un altro programma potrebbe averne creato uno in questo istante.
        let written = files_in_commit(git.reader(), layout, target, &new).await?;
        if let Some(written) = choose(written.iter().map(String::as_str))? {
            remove_files(layout, &written)?;
        }
    }
    Ok(())
}
