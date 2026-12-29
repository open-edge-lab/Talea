//! Ciò che un file contiene e git non registra, come i risultati di un notebook, finisce nel cestino prima che qualcosa
//! lo sostituisca.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use talea_core::{ChosenFiles, OperationError, RepositoryPath};
use talea_git::Arrival;

use super::ChangeTurn;

/// File la cui versione di prima è nel cestino. L'utente lo saprà quando l'operazione è finita, anche se nel frattempo si
/// è fermata sui conflitti.
#[derive(Debug, Default)]
pub struct KeptInTrash(Mutex<BTreeSet<String>>);

impl KeptInTrash {
    fn add(&self, files: impl IntoIterator<Item = String>) {
        self.lock(|known| known.extend(files));
    }

    /// Da dire una volta sola.
    pub fn take(&self) -> Vec<String> {
        self.lock(std::mem::take).into_iter().collect()
    }

    fn lock<T>(&self, work: impl FnOnce(&mut BTreeSet<String>) -> T) -> T {
        // Dentro c'è un elenco di nomi, sempre valido.
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Da chiamare prima che un'operazione porti dei file nella cartella.
pub async fn keep_unregistered(
    turn: &ChangeTurn,
    arrivals: &[Arrival],
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let filters = git.stripping_filters();
    let found = filters.stripped_by(git.reader(), layout, arrivals).await?;
    put_copies_in_trash(turn, found).await
}

/// Come [`keep_unregistered`], per dei file che lasciano il posto ad altri. Con `arrivals` contano solo quelli che non
/// torneranno com'erano, perché l'operazione li cambia.
pub async fn keep_unregistered_among(
    turn: &ChangeTurn,
    files: &ChosenFiles,
    arrivals: Option<&[Arrival]>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let filters = git.stripping_filters();
    // Quasi sempre.
    if filters.is_empty() {
        return Ok(());
    }
    let found = if let Some(arrivals) = arrivals {
        filters.stripped_by(git.reader(), layout, arrivals).await?
    } else {
        let files = files.iter().cloned().collect();
        filters.stripped_among(git.reader(), layout, files).await?
    };
    let chosen: BTreeSet<_> = files.iter().collect();
    let found = found.into_iter().filter(|path| chosen.contains(path));
    put_copies_in_trash(turn, found.collect()).await
}

async fn put_copies_in_trash(
    turn: &ChangeTurn,
    files: Vec<RepositoryPath>,
) -> Result<(), OperationError> {
    if files.is_empty() {
        return Ok(());
    }
    let names: Vec<_> = files.iter().map(ToString::to_string).collect();
    turn.trash()
        .take_copies(turn.layout().root(), &files)
        .await?;
    turn.repository().kept_in_trash().add(names);
    Ok(())
}
