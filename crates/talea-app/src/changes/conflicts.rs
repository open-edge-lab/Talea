//! Scelte sui file in conflitto. Ognuna si può annullare, anche mentre l'operazione è in pausa.

use talea_core::{ConflictSide, OperationError, RepositoryPath, Resolution};
use talea_git::{
    ComposedText, ConflictChange, ConflictState, GitError, Stamps, forget_chosen_versions,
    read_resolved, wait_until_stage_is_free,
};

use super::ChangeTurn;
use super::conflict_return::{change_reversibly, files_of};
use super::local_work::{LocalWork, Scope};
use super::returning::remember_choice;
use crate::undo::{Inverse, Moment, UndoLabel, UndoStep};

/// Dove le due parti si scontrano, tiene la versione di una. Altrove restano le modifiche di tutte e due.
pub async fn choose_version(
    turn: &ChangeTurn,
    path: &RepositoryPath,
    side: ConflictSide,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let prepare = async |state| ConflictChange::choosing(git, layout, state, side).await;
    let written = change(turn, path, UndoLabel::resolved(path), prepare).await?;
    if let Some(written) = written {
        remember_choice(turn, path, &written).await;
    }
    Ok(())
}

/// Risolve un conflitto con il testo che l'utente ha composto guardando le due versioni.
pub async fn resolve_as_composed(
    turn: &ChangeTurn,
    path: &RepositoryPath,
    composed: ComposedText<'_>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let prepare = async |state| ConflictChange::composing(git, layout, state, composed).await;
    let changed = change(turn, path, UndoLabel::resolved(path), prepare);
    changed.await.map(drop)
}

/// Segna come risolto un file modificato a mano, con ciò che contiene adesso.
pub async fn resolve_as_edited(
    turn: &ChangeTurn,
    path: &RepositoryPath,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let prepare = async |state| ConflictChange::accepting(git, layout, state).await;
    let changed = change(turn, path, UndoLabel::resolved(path), prepare);
    changed.await.map(drop)
}

/// Fa tornare in un file già risolto tutte e due le versioni, per modificarlo a mano.
pub async fn reopen_for_editing(
    turn: &ChangeTurn,
    path: &RepositoryPath,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let prepare = async |state| ConflictChange::reopening(git, layout, state).await;
    let label = UndoLabel::ConflictReopened {
        path: path.to_string(),
    };
    let written = change(turn, path, label, prepare).await?;
    if let Some(written) = written {
        remember_choice(turn, path, &written).await;
    }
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

/// Finché `prepare` lavora non cambia nulla: se la scelta non si può fare basta dirlo. Restituisce quando è stato
/// scritto il file nuovo, se il file è cambiato.
async fn change(
    turn: &ChangeTurn,
    path: &RepositoryPath,
    label: UndoLabel,
    prepare: impl AsyncFnOnce(ConflictState) -> Result<ConflictChange, GitError>,
) -> Result<Option<Stamps>, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    // Può essere un commit che sta finendo: quando ha finito qui può essere cambiato tutto.
    wait_until_stage_is_free(layout).await?;
    // Il file può già contenere delle correzioni fatte a mano: scegliendo una versione sparirebbero.
    let copy = LocalWork::keep(turn, files_of(path), Scope::Files).await?;
    let state = ConflictState::read(git.reader(), layout, path).await?;
    let change = prepare(state.clone()).await?;
    let moment = Moment::of(&state);
    let (back, written) = change_reversibly(turn, state, change, copy).await?;
    let actions = vec![Inverse::RestoreConflict(Box::new(back))];
    turn.journal().record(UndoStep::at(moment, label, actions));
    Ok(written)
}
