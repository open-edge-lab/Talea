//! File che Talea stava sostituendo quando è stata chiusa.

use std::collections::BTreeSet;

use talea_core::{OperationError, RepositoryLayout};
use talea_git::{Journal, LeftAside, return_moved_files};

use super::trash::{TrashCan, free_place};

/// Li rimette al loro posto. Uno che non può tornare, perché intanto lì c'è altro, va nel cestino: può averlo scritto
/// l'utente, e non è in nessun altro posto.
pub async fn return_interrupted(layout: &RepositoryLayout, journal: &Journal, trash: &TrashCan) {
    for left in return_moved_files(layout, journal) {
        let path = left.path().clone();
        if let Err(error) = put_in_trash(layout, trash, left).await {
            tracing::error!(%error, %path, "a replaced file is not in the trash");
        }
    }
}

async fn put_in_trash(
    layout: &RepositoryLayout,
    trash: &TrashCan,
    left: LeftAside,
) -> Result<(), OperationError> {
    // Se il cestino non lo accetta resta lì, dove l'utente lo vede.
    let place = free_place(layout, left.path(), &BTreeSet::new());
    left.move_to(&place)?;
    trash.take(layout.root(), vec![place]).await
}
