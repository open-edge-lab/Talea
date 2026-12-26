//! Cartelle di lavoro collegate allo stesso repository.

use std::path::Path;

use talea_core::{ErrorCode, Head, OperationError};
use talea_git::{Destination, NamedReference, add_work_tree, read_references, remove_work_tree};

use super::ChangeTurn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Crea una cartella di lavoro. Se `destination` è un branch nuovo, Annulla elimina anche quello.
pub async fn add_linked_folder(
    turn: &ChangeTurn,
    folder: &Path,
    destination: Destination<'_>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    add_work_tree(git, layout, folder, destination).await?;
    let mut actions = vec![Inverse::RemoveWorkTree {
        folder: folder.to_owned(),
    }];
    if let Destination::NewBranch { name, .. } | Destination::Tracking { name, .. } = destination {
        let branch = NamedReference::branch(name);
        actions.push(Inverse::DeleteBranch {
            name: name.clone(),
            created: NamedReference::read(git.reader(), layout, branch).await?,
        });
    }
    let label = UndoLabel::WorkTreeAdded {
        folder: folder.to_string_lossy().into_owned(),
    };
    turn.journal().record(UndoStep::new(label, actions));
    Ok(())
}

/// Vero se git conosce la cartella come una di quelle collegate, anche se non c'è più.
pub async fn is_linked(turn: &ChangeTurn, folder: &Path) -> Result<bool, OperationError> {
    let references = read_references(turn.git().reader(), turn.layout()).await?;
    let mut known = references.work_trees.iter();
    Ok(known.any(|known| known.path == folder))
}

/// Vero se si lavora su questo branch in un'altra cartella: spostandolo, i suoi file sembrerebbero tutti modificati.
pub async fn is_open_elsewhere(
    turn: &ChangeTurn,
    reference: &NamedReference,
) -> Result<bool, OperationError> {
    let Some(name) = reference.name.strip_prefix("refs/heads/") else {
        return Ok(false);
    };
    let references = read_references(turn.git().reader(), turn.layout()).await?;
    let mut others = references.work_trees.iter().filter(|it| !it.is_current);
    Ok(others.any(|other| other.branch.as_deref() == Some(name)))
}

/// Elimina una cartella collegata, se non contiene modifiche.
pub async fn remove_folder(turn: &ChangeTurn, folder: &Path) -> Result<(), OperationError> {
    let git = turn.git();
    // Può avere impostazioni tutte sue: senza la fiducia dell'utente i filtri restano spenti.
    let is_trusted = turn.trusts_folder(folder).await;
    let reader = if is_trusted {
        git.reader().clone()
    } else {
        git.reader().without_filters()
    };
    Ok(remove_work_tree(git, &reader, turn.layout(), folder).await?)
}

/// Elimina una cartella di lavoro fra quelle collegate. Non quella aperta, né la principale.
pub async fn remove_linked_folder(turn: &ChangeTurn, folder: &Path) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let references = read_references(git.reader(), layout).await?;
    let mut known = references.work_trees.into_iter();
    let known = known.find(|known| known.path == folder && !known.is_current);
    let known = known.ok_or_else(|| {
        let detail = "it is not another work tree of this repository";
        OperationError::new(ErrorCode::PathNotFound, detail)
    })?;
    remove_folder(turn, folder).await?;
    let head = known.commit.map(|commit| match known.branch {
        Some(name) => Head::Branch { name, commit },
        None => Head::Detached { commit },
    });
    if let Some(head) = head {
        let label = UndoLabel::WorkTreeRemoved {
            folder: folder.to_string_lossy().into_owned(),
        };
        let folder = folder.to_owned();
        let back = Inverse::AddWorkTree { folder, head };
        turn.journal().record(UndoStep::new(label, vec![back]));
    }
    Ok(())
}
