//! Ciò che un file contiene e git non registra, come i risultati di un notebook, finisce nel cestino prima che qualcosa
//! lo sostituisca.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use talea_core::{ChosenFiles, ErrorCode, Head, OperationError, RepositoryPath};
use talea_git::{
    Arrival, Purpose, SavedFiles, StagedFiles, Stamps, is_work_file, read_arriving, read_head,
    wait_for_stage, written_from_stage,
};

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

/// Da chiamare prima che un'operazione porti dei file nella cartella. Restituisce le copie esatte: se poi non riesce,
/// vanno rimesse con [`put_back_whole`].
pub async fn keep_unregistered(
    turn: &ChangeTurn,
    arrivals: &[Arrival],
) -> Result<SavedFiles, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let filters = git.stripping_filters();
    let found = filters.stripped_by(git.reader(), layout, arrivals).await?;
    keep_exactly(turn, found).await
}

/// Come [`keep_unregistered`], per dei file che lasciano il posto ad altri.
pub async fn keep_unregistered_among(
    turn: &ChangeTurn,
    files: &ChosenFiles,
) -> Result<(), OperationError> {
    let found = find_unregistered(turn, files).await?;
    keep_exactly(turn, found).await.map(drop)
}

/// Git ha riscritto dei file partendo da ciò che registra, ma l'operazione non è riuscita e si è di nuovo su `before`:
/// tornano com'erano, con ciò che ne mancava. Uno in cui intanto ha scritto l'utente resta com'è.
pub async fn put_back_whole(
    turn: &ChangeTurn,
    before: &Head,
    whole: &SavedFiles,
) -> Result<(), OperationError> {
    let files: Vec<_> = whole.fingerprints().into_keys().collect();
    // Quasi sempre.
    let Ok(chosen) = ChosenFiles::try_from(files) else {
        return Ok(());
    };
    let (git, layout) = (turn.git(), turn.layout());
    let head = read_head(git.reader(), layout).await?;
    if head.commit() != before.commit() {
        // Un altro commit può averli cambiati: sopra di lui sembrerebbero modifiche che ne tolgono il contenuto.
        return Ok(());
    }
    // Prima di guardare che cosa contengono: ciò che si salva dopo non si sostituisce.
    let seen = Stamps::of(layout, chosen.iter());
    let now = SavedFiles::read(git, layout, &chosen, Purpose::Recognise).await?;
    let changed = whole.changed_in(&now);
    let present = changed
        .into_iter()
        .filter(|path| is_work_file(layout, path));
    // Byte per byte. Per ciò che git ne registra anche un notebook appena rieseguito sembrerebbe suo, e i risultati
    // nuovi sparirebbero.
    let written = written_from_stage(git.reader(), layout, present.collect()).await?;
    whole.only(&written).restore(git, layout, &seen).await?;
    if let Ok(written) = ChosenFiles::try_from(written.into_iter().collect::<Vec<_>>()) {
        // Lo stage ricorda ancora le dimensioni del file che aveva scritto git, e questo sembrerebbe modificato.
        let staged = StagedFiles::read(git.reader(), layout, &written).await?;
        staged.restore(git, layout).await?;
    }
    turn.kept_in_trash().forget_those_back().await;
    Ok(())
}

/// Mette nel cestino la copia dei file che non sono tornati com'erano, fra quelli che si erano tolti: non è in nessun
/// altro posto. Quelli `in_trash` ci sono già. Restituisce l'errore da dare all'utente: quello che ha fermato tutto, o
/// dove trova quei file.
pub async fn keep_what_is_not_back(
    turn: &ChangeTurn,
    work: &LocalWork,
    was_taken: impl Fn(&RepositoryPath) -> bool,
    in_trash: &BTreeSet<RepositoryPath>,
    stopped: OperationError,
) -> OperationError {
    let copying = async {
        let back = match wait_for_stage(turn.layout(), Duration::ZERO).await {
            Ok(()) => work.unchanged(turn).await?,
            // Chi lo sta usando può essere un altro comando di git, che questi file li deve ancora scrivere.
            Err(_) => Vec::new(),
        };
        let files = work.files().iter().cloned();
        let left = files.filter(|path| was_taken(path) && !back.contains(path));
        let (kept, left): (Vec<_>, Vec<_>) = left.partition(|path| in_trash.contains(path));
        let copies = write_copies(turn, &work.contents_of(&left)).await?;
        Ok::<_, OperationError>((!kept.is_empty(), copies))
    };
    let (has_kept, copies) = match copying.await {
        Ok(copied) => copied,
        Err(error) => {
            tracing::error!(%error, "the changes that did not come back have no copy");
            return stopped;
        }
    };
    if !has_kept && copies.is_empty() {
        return stopped;
    }
    if !copies.is_empty()
        && let Err(error) = turn.trash().take(turn.layout().root(), copies).await
    {
        // Restano accanto agli originali.
        tracing::error!(%error, "the changes that did not come back are not in the trash");
    }
    let detail = format!("some local changes are not back: {}", stopped.detail);
    OperationError::new(ErrorCode::LocalChangesTrashed, detail)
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
    put_in_trash(turn, &work.contents_of(&leaving)).await?;
    returning.forget(&leaving);
    Ok(returning)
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
    turn.kept_in_trash().add(files);
    Ok(())
}

/// Esegue ciò che può sostituire dei file. Se non riesce, delle copie nel cestino di quelli ancora interi non c'è nulla
/// da dire: ne parlerebbe un'altra operazione, che non c'entra.
pub async fn telling_of_copies<T>(
    turn: &ChangeTurn,
    work: impl Future<Output = Result<T, OperationError>>,
) -> Result<T, OperationError> {
    let outcome = work.await;
    if outcome.is_err() {
        turn.kept_in_trash().forget_those_back().await;
    }
    outcome
}

/// I file sono ancora al loro posto: se il cestino non li accetta non si sostituirà nulla.
async fn keep_exactly(
    turn: &ChangeTurn,
    files: Vec<RepositoryPath>,
) -> Result<SavedFiles, OperationError> {
    // Quasi sempre.
    let Ok(files) = ChosenFiles::try_from(files) else {
        return Ok(SavedFiles::default());
    };
    let whole = SavedFiles::read(turn.git(), turn.layout(), &files, Purpose::Keep).await?;
    put_in_trash(turn, &whole).await?;
    Ok(whole)
}

async fn put_in_trash(turn: &ChangeTurn, whole: &SavedFiles) -> Result<(), OperationError> {
    let copies = write_copies(turn, whole).await?;
    let taken = take_copies(turn, whole, copies.clone()).await;
    if taken.is_err() {
        for copy in copies {
            // Una che non si riesce a togliere resta accanto all'originale, dove l'utente la vede.
            let _ = std::fs::remove_file(copy);
        }
    }
    taken
}
