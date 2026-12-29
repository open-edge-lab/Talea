//! Ciò che un file contiene e git non registra, come i risultati di un notebook, finisce nel cestino prima che qualcosa
//! lo sostituisca.

use std::collections::BTreeSet;
use std::path::PathBuf;

use talea_core::{ChosenFiles, ErrorCode, OperationError, RepositoryPath};
use talea_git::{Arrival, Purpose, SavedFiles, read_arriving};

use super::ChangeTurn;
use super::local_work::LocalWork;
use super::trash::free_place;

/// Che cosa sarà dei file che si mettono da parte.
#[derive(Debug, Clone, Copy)]
pub enum Fate<'a> {
    /// Torneranno, ma l'operazione cambierà quelli che porta: non saranno più come prima.
    Returning { arrivals: &'a [Arrival] },
    /// Nella cartella ne arriva un'altra versione.
    Leaving,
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

/// Come [`keep_unregistered`], per dei file che lasciano il posto ad altri.
pub async fn keep_unregistered_among(
    turn: &ChangeTurn,
    files: &ChosenFiles,
) -> Result<(), OperationError> {
    let found = find_unregistered(turn, files).await?;
    put_copies_in_trash(turn, found).await
}

/// Mette nel cestino ciò che uno stash non può contenere, fra i file di cui `work` ha la copia esatta. Restituisce le
/// copie di quelli che dovrebbero tornare interi: se non succede, vanno nel cestino anche loro.
///
/// Da chiamare dopo la copia, e prima di toglierli dalla cartella: uno salvato nel mezzo si nota allora.
pub async fn keep_what_a_stash_loses(
    turn: &ChangeTurn,
    work: &LocalWork,
    fate: Fate<'_>,
) -> Result<SavedFiles, OperationError> {
    let found = find_unregistered(turn, work.files()).await?;
    // Quasi sempre.
    if found.is_empty() {
        return Ok(SavedFiles::default());
    }
    let mut returning = work.contents_of(&found);
    let leaving = match fate {
        Fate::Leaving => found,
        Fate::Returning { arrivals } => {
            let (git, layout) = (turn.git().reader(), turn.layout());
            let arriving = read_arriving(git, layout, arrivals).await;
            // Se non si sa quali, possono essere tutti.
            let is_replaced = |path: &RepositoryPath| match &arriving {
                Some(arriving) => arriving.contains(path.as_str()),
                None => !arrivals.is_empty(),
            };
            found.into_iter().filter(is_replaced).collect()
        }
    };
    let whole = work.contents_of(&leaving);
    let copies = write_copies(turn, &whole).await?;
    if let Err(error) = take_copies(turn, &whole, copies.clone()).await {
        // I file sono ancora al loro posto, e non si sostituirà nulla.
        for copy in copies {
            let _ = std::fs::remove_file(copy);
        }
        return Err(error);
    }
    returning.forget(&leaving);
    Ok(returning)
}

/// Fra dei file, quelli che contengono qualcosa che git non registra, e che quindi in uno stash non finirebbe.
async fn find_unregistered(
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
/// Se non ci riesce lo dice solo il log, perché a questo punto non c'è più nulla da fermare. Le copie restano nella
/// cartella, dove l'utente le vede.
pub async fn keep_whole(turn: &ChangeTurn, files: &SavedFiles) {
    let keeping = async { take_copies(turn, files, write_copies(turn, files).await?).await };
    if let Err(error) = keeping.await {
        tracing::error!(%error, "what git does not register is not in the trash");
    }
}

/// Accanto a dove stavano gli originali.
async fn write_copies(
    turn: &ChangeTurn,
    files: &SavedFiles,
) -> Result<Vec<PathBuf>, OperationError> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let (git, layout) = (turn.git().reader(), turn.layout());
    let mut taken = BTreeSet::new();
    let place = |path: &RepositoryPath| {
        let place = free_place(layout, path, &taken);
        taken.insert(place.clone());
        place
    };
    Ok(files.copy_to(git, layout, place).await?)
}

async fn take_copies(
    turn: &ChangeTurn,
    files: &SavedFiles,
    copies: Vec<PathBuf>,
) -> Result<(), OperationError> {
    if copies.is_empty() {
        return Ok(());
    }
    turn.trash().take(turn.layout().root(), copies).await?;
    turn.kept_in_trash().add(files.names());
    Ok(())
}

/// Da chiamare quando dei file di cui c'è una copia nel cestino sono di nuovo al loro posto: di quelli tornati identici
/// non c'è nulla da dire.
pub async fn forget_those_back(turn: &ChangeTurn, whole: &SavedFiles) {
    let files = whole.names().into_iter().filter_map(RepositoryPath::parse);
    let files: Vec<_> = files.collect();
    let Ok(chosen) = ChosenFiles::try_from(files.clone()) else {
        return;
    };
    let (git, layout) = (turn.git(), turn.layout());
    match SavedFiles::read(git, layout, &chosen, Purpose::Recognise).await {
        Ok(now) => {
            let mut back = whole.clone();
            back.forget(&whole.changed_in(&now));
            turn.kept_in_trash().forget(&back);
        }
        // Al più si parla di una copia che non serviva.
        Err(error) => tracing::warn!(%error, "the files that came back were not compared"),
    }
}

/// Esegue ciò che può sostituire dei file. Se non riesce, e sono ancora al loro posto, delle copie nel cestino non c'è
/// nulla da dire: ne parlerebbe un'altra operazione, che non c'entra.
pub async fn telling_of_copies<T>(
    turn: &ChangeTurn,
    work: impl Future<Output = Result<T, OperationError>>,
) -> Result<T, OperationError> {
    let before = turn.kept_in_trash().names();
    let outcome = work.await;
    let is_in_place = |error: &OperationError| error.code != ErrorCode::LocalChangesStashed;
    if outcome.as_ref().is_err_and(is_in_place) {
        turn.kept_in_trash().keep_only(&before);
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
    turn.trash()
        .take_copies(turn.layout().root(), &files)
        .await?;
    let names = files.iter().map(ToString::to_string);
    turn.kept_in_trash().add(names);
    Ok(())
}
