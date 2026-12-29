//! Ciò che un file contiene e git non registra, come i risultati di un notebook, finisce nel cestino prima che qualcosa
//! lo sostituisca.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use talea_core::{ChosenFiles, ErrorCode, OperationError, RepositoryPath};
use talea_git::{Arrival, SavedFiles};

use super::ChangeTurn;
use super::trash::free_place;

/// File la cui versione di prima è nel cestino. L'utente lo saprà quando l'operazione è finita, anche se nel frattempo
/// si è fermata sui conflitti.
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

/// Come [`keep_unregistered`], per dei file che lasciano il posto ad altri. Dice di quali ora c'è una copia.
pub async fn keep_unregistered_among(
    turn: &ChangeTurn,
    files: &ChosenFiles,
) -> Result<Vec<RepositoryPath>, OperationError> {
    let found = find_unregistered(turn, files).await?;
    put_copies_in_trash(turn, found.clone()).await?;
    Ok(found)
}

/// Come [`keep_unregistered_among`], ma solo di quelli che non torneranno com'erano, perché l'operazione li cambia.
pub async fn keep_unregistered_changing(
    turn: &ChangeTurn,
    files: &ChosenFiles,
    arrivals: &[Arrival],
) -> Result<Vec<RepositoryPath>, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let filters = git.stripping_filters();
    let mut found = filters.stripped_by(git.reader(), layout, arrivals).await?;
    let chosen: BTreeSet<_> = files.iter().collect();
    found.retain(|path| chosen.contains(path));
    put_copies_in_trash(turn, found.clone()).await?;
    Ok(found)
}

/// Fra dei file, quelli che contengono qualcosa che git non registra, e che quindi in uno stash non finirebbe.
pub async fn find_unregistered(
    turn: &ChangeTurn,
    files: &ChosenFiles,
) -> Result<Vec<RepositoryPath>, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let filters = git.stripping_filters();
    // Quasi sempre.
    if filters.is_empty() {
        return Ok(Vec::new());
    }
    let files = files.iter().cloned().collect();
    Ok(filters.stripped_among(git.reader(), layout, files).await?)
}

/// Mette nel cestino delle copie esatte: le modifiche restano in uno stash, che di questi file non contiene tutto, e
/// quando Talea si chiude nessun altro se ne ricorda.
///
/// Se non ci riesce lo dice solo il log, perché a questo punto non c'è più nulla da fermare.
pub async fn keep_whole(turn: &ChangeTurn, files: &SavedFiles) {
    if files.is_empty() {
        return;
    }
    let (git, layout) = (turn.git().reader(), turn.layout());
    let kept = async {
        let place = |path: &RepositoryPath| free_place(layout, path);
        let copies = files.copy_to(git, layout, place).await?;
        turn.trash().take(layout.root(), copies).await
    };
    match kept.await {
        Ok(()) => turn.repository().kept_in_trash().add(files.names()),
        Err(error) => tracing::error!(%error, "what git does not register is not in the trash"),
    }
}

/// Esegue ciò che può sostituire dei file. Se non riesce, e sono ancora al loro posto, delle copie nel cestino non c'è
/// nulla da dire: ne parlerebbe un'altra operazione, che non c'entra.
pub async fn telling_of_copies<T>(
    turn: &ChangeTurn,
    work: impl Future<Output = Result<T, OperationError>>,
) -> Result<T, OperationError> {
    let outcome = work.await;
    let is_in_place = |error: &OperationError| error.code != ErrorCode::LocalChangesStashed;
    if outcome.as_ref().is_err_and(is_in_place) {
        turn.repository().kept_in_trash().take();
    }
    outcome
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
