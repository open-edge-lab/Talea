//! Scelte sui file in conflitto. Ognuna si può annullare, anche mentre l'operazione è in pausa.

use talea_core::{
    ChosenFiles, ConflictSide, ErrorCode, OperationError, RepositoryPath, Resolution,
};
use talea_git::{
    ComposedText, GitError, StagedFile, Stamps, choose_side, forget_chosen_versions,
    has_conflict_markers, mark_resolved, read_resolved, read_status, reopen_conflict,
    write_composed,
};

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope};
use super::returning::remember_choice;
use super::work_return::WorkReturn;
use crate::undo::{Inverse, Moment, UndoLabel, UndoStep};

/// Dove le due parti si scontrano, tiene la versione di una. Altrove restano le modifiche di tutte e due.
pub async fn choose_version(
    turn: &ChangeTurn,
    path: &RepositoryPath,
    side: ConflictSide,
) -> Result<(), OperationError> {
    let work = async |seen: &Stamps| choose_side(turn.git(), turn.layout(), path, side, seen).await;
    let label = UndoLabel::ConflictResolved {
        path: path.to_string(),
    };
    change_conflict(turn, path, label, work).await?;
    remember_choice(turn, path).await;
    Ok(())
}

/// Risolve un conflitto con il testo che l'utente ha composto guardando le due versioni.
pub async fn resolve_as_composed(
    turn: &ChangeTurn,
    path: &RepositoryPath,
    composed: ComposedText<'_>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let work = async |seen: &Stamps| write_composed(git, layout, path, composed, seen).await;
    let label = UndoLabel::ConflictResolved {
        path: path.to_string(),
    };
    change_conflict(turn, path, label, work).await
}

/// Segna come risolto un file modificato a mano, con ciò che contiene adesso.
pub async fn resolve_as_edited(
    turn: &ChangeTurn,
    path: &RepositoryPath,
) -> Result<(), OperationError> {
    if has_conflict_markers(turn.layout(), path)? {
        let detail = format!("{path} still shows both versions");
        return Err(OperationError::new(ErrorCode::ConflictMarkersLeft, detail));
    }
    let work = async |_: &Stamps| mark_resolved(turn.git(), turn.layout(), path).await;
    let label = UndoLabel::ConflictResolved {
        path: path.to_string(),
    };
    change_conflict(turn, path, label, work).await
}

/// Fa tornare in un file già risolto tutte e due le versioni, per modificarlo a mano.
pub async fn reopen_for_editing(
    turn: &ChangeTurn,
    path: &RepositoryPath,
) -> Result<(), OperationError> {
    let work = async |seen: &Stamps| reopen_conflict(turn.git(), turn.layout(), path, seen).await;
    let label = UndoLabel::ConflictReopened {
        path: path.to_string(),
    };
    change_conflict(turn, path, label, work).await?;
    remember_choice(turn, path).await;
    Ok(())
}

/// Come [`reopen_for_editing`], ma solo se era stata scelta una delle due versioni. Un conflitto ancora
/// aperto resta com'è, e anche un file risolto a mano: contiene il lavoro dell'utente.
pub async fn reopen_if_chosen(
    turn: &ChangeTurn,
    path: &RepositoryPath,
) -> Result<(), OperationError> {
    let resolved = read_resolved(turn.git().reader(), turn.layout()).await?;
    let mut known = resolved.iter().filter(|known| known.path == path.as_str());
    match known.next().map(|known| known.resolution) {
        Some(Resolution::Ours | Resolution::Theirs) => reopen_for_editing(turn, path).await,
        Some(Resolution::Edited) | None => Ok(()),
    }
}

/// Da chiamare quando un'operazione è finita: le scelte sui suoi conflitti non contano più, e non si possono più
/// annullare.
pub fn forget_conflicts(turn: &ChangeTurn) {
    turn.journal().forget_conflicts();
    forget_chosen_versions(turn.layout());
}

/// Rifiuta di mettere in stage dei file che mostrano ancora tutte e due le versioni di un conflitto: git li
/// darebbe per risolti, e finirebbero così nel commit.
pub async fn refuse_open_conflicts(
    turn: &ChangeTurn,
    files: &ChosenFiles,
) -> Result<(), OperationError> {
    let layout = turn.layout();
    let is_marked = |path: &&RepositoryPath| has_conflict_markers(layout, path).unwrap_or(false);
    let marked: Vec<_> = files.iter().filter(is_marked).cloned().collect();
    // Quasi sempre nessuno, e non serve chiedere altro a git. I segni possono anche far parte di un testo.
    if marked.is_empty() {
        return Ok(());
    }
    let status = read_status(turn.git().reader(), layout).await?;
    let mut open = status.conflicted.iter().map(|file| file.path.as_str());
    match open.find(|name| marked.iter().any(|path| path.as_str() == *name)) {
        Some(name) => {
            let detail = format!("{name} still shows both versions");
            Err(OperationError::new(ErrorCode::ConflictMarkersLeft, detail))
        }
        None => Ok(()),
    }
}

/// `work` riceve quando era stato scritto il file di cui c'è una copia.
async fn change_conflict(
    turn: &ChangeTurn,
    path: &RepositoryPath,
    label: UndoLabel,
    work: impl AsyncFnOnce(&Stamps) -> Result<(), GitError>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let files = ChosenFiles::from(path.clone());
    // Il file può già contenere delle correzioni fatte a mano: scegliendo una versione sparirebbero.
    let contents = LocalWork::keep(turn, files, Scope::Files).await?;
    let before = StagedFile::read(git.reader(), layout, path).await?;
    if let Err(error) = work(contents.stamps()).await {
        contents.try_to_put_back(turn).await;
        if let Err(problem) = before.restore(git, layout).await {
            tracing::error!(%problem, "the conflict could not be put back");
        }
        return Err(error.into());
    }
    let back = WorkReturn::after_git(turn, contents, None).await?;
    let after = StagedFile::read(git.reader(), layout, path).await?;
    let actions = vec![
        Inverse::RestoreWork(Box::new(back)),
        Inverse::RestoreStagedFile { before, after },
    ];
    let moment = Moment::now(git.reader(), layout).await?;
    turn.journal().record(UndoStep::at(moment, label, actions));
    Ok(())
}
