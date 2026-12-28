//! Modifiche locali tornate dopo un pull, dove si scontrano con ciò che è arrivato: l'utente sceglie fra le sue e
//! quelle arrivate, poi conclude. O abbandona, e si torna a prima del pull.
//!
//! Finché non ha finito lo stash resta intero. Che il ritorno sia in pausa lo dice un appunto fra i dati di git: vale
//! anche dopo aver chiuso Talea.

mod abandon;
mod choices;

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{
    ChosenFiles, CommitId, ErrorCode, Head, OperationError, RepositoryPath, WorkTreeStatus,
};
use talea_git::{
    ChosenVersions, ReturningStash, drop_stash, find_absent, find_hand_written,
    forget_chosen_versions, forget_returning, has_conflict_markers, is_work_file, known_contents,
    read_head, read_registered, read_returning, read_status, settle_choices, stash_files,
    write_returning,
};

pub use self::abandon::abandon_return;
use self::choices::has_writing;
use super::ChangeTurn;
use super::conflicts::forget_conflicts;
use super::local_work::{ChangedFiles, LocalWork, choose, parse_all};
use super::moving::{ChangeOutcome, record_step};
use super::parking::{Returned, forget_left_behind};
use super::work_return::WorkReturn;
use crate::undo::{Inverse, UndoLabel};

/// L'operazione dopo la quale le modifiche sono tornate, e come annullarla senza di loro.
pub type Reversible = (UndoLabel, Vec<Inverse>);

/// Ciò che si sa delle modifiche che stanno tornando, finché l'utente sceglie. Si perde chiudendo Talea.
#[derive(Debug, Default)]
pub struct ReturningWork(Mutex<Option<Returning>>);

#[derive(Debug, Clone)]
struct Returning {
    /// Manca se non si può annullare.
    operation: Option<Reversible>,
    returned: Returned,
    /// I file com'erano quando sono tornati: da lì in poi li ha cambiati l'utente.
    left: Option<LocalWork>,
}

impl ReturningWork {
    /// Niente se riguarda altre modifiche.
    fn find(&self, stash: CommitId) -> Option<Returning> {
        let known = self.lock();
        let known = known.as_ref().filter(|it| it.returned.stash == stash);
        known.cloned()
    }

    fn remember(&self, returning: Returning) {
        *self.lock() = Some(returning);
    }

    fn update(&self, newer: LocalWork) {
        if let Some(Returning {
            left: Some(left), ..
        }) = &mut *self.lock()
        {
            left.update(newer);
        }
    }

    fn is_empty(&self) -> bool {
        self.lock().is_none()
    }

    fn forget(&self) {
        *self.lock() = None;
    }

    fn lock(&self) -> MutexGuard<'_, Option<Returning>> {
        // Dentro c'è un solo valore, sempre valido.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Le modifiche sono nella cartella: da qui in poi il ritorno è in pausa.
pub async fn pause_return(
    turn: &ChangeTurn,
    operation: Option<Reversible>,
    returned: Returned,
) -> Result<(), OperationError> {
    let layout = turn.layout();
    let stash = returned.stash;
    let head = read_head(turn.git().reader(), layout).await?;
    let (Head::Branch { name, .. }, files) =
        (head, returned_files(turn, stash, Some(&returned)).await?)
    else {
        let detail = "the current branch changed while the local changes were coming back";
        return Err(OperationError::new(ErrorCode::LocalChangesStashed, detail));
    };
    let left = match files {
        Some(files) => Some(look_at(turn, files).await?),
        None => None,
    };
    let returning = ReturningStash {
        stash,
        // Non dove si trova adesso: un commit arrivato dopo non è dell'operazione.
        moved: operation.as_ref().and_then(movement_of),
        branch: name,
    };
    // Un'operazione conclusa dal terminale può averle lasciate lì: di questi file non dicono nulla.
    forget_chosen_versions(layout);
    write_returning(layout, &returning)?;
    // Fino a qui erano solo da parte.
    forget_left_behind(layout, stash);
    turn.repository().returning().remember(Returning {
        operation,
        returned,
        left,
    });
    Ok(())
}

/// I file come li ha lasciati git. Mancano quelli in cui l'utente ha scritto mentre tornavano: guardandoli adesso
/// sembrerebbe che ce li abbia messi lui, e abbandonando sparirebbe ciò che ha scritto.
async fn look_at(turn: &ChangeTurn, files: ChosenFiles) -> Result<LocalWork, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    // Prima si guarda, poi si controlla: ciò che si salva nel mezzo risulta scritto dall'utente.
    let mut left = LocalWork::look(turn, files.clone()).await?;
    let present = files.iter().filter(|path| is_work_file(layout, path));
    let present: Vec<_> = present.cloned().collect();
    let known = known_contents(git, layout, present.clone()).await?;
    let unknown = present.into_iter().filter(|path| !known.contains(path));
    let unknown: Vec<_> = unknown.collect();
    let written = find_hand_written(git, layout, &unknown, &[]).await?;
    left.remember_only(|path| !written.contains(path));
    Ok(left)
}

/// Da chiamare quando in un file Talea ha scritto la versione che l'utente ha scelto: non l'ha scritta lui, e per
/// tornare indietro non serve conservarla.
pub async fn remember_choice(turn: &ChangeTurn, path: &RepositoryPath) {
    let returning = turn.repository().returning();
    // Quasi sempre il conflitto è di un'altra operazione.
    if returning.is_empty() {
        return;
    }
    match LocalWork::look(turn, ChosenFiles::from(path.clone())).await {
        Ok(now) => returning.update(now),
        // Al più la versione resterà in uno stash.
        Err(error) => tracing::warn!(%error, "a chosen version will look written by hand"),
    }
}

/// Commit da cui è partita un'operazione, e quello a cui è arrivata.
fn movement_of((_, actions): &Reversible) -> Option<[CommitId; 2]> {
    actions.iter().find_map(|action| match action {
        Inverse::GoBack { from, to } => Some([to.commit()?, from.commit()?]),
        _ => None,
    })
}

/// L'utente ha scelto. Restano le sue modifiche, con in stage ciò che c'era prima.
pub async fn finish_return(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    if !status.conflicted.is_empty() {
        let detail = "some files are still in conflict";
        return Err(OperationError::new(ErrorCode::ConflictsLeft, detail));
    }
    read_pause(turn, stash).await?;
    let known = turn.repository().returning().find(stash);
    let choices = match &known {
        Some(known) => has_writing(turn, known).await?,
        None => false,
    };
    let resolved = status
        .resolved
        .iter()
        .map(|conflict| conflict.path.as_str());
    let is_settled = settle_choices(git, layout, stash, resolved).await?;
    let is_whole = is_settled && is_all_there(turn, &status, stash, known.as_ref()).await?;
    forget_conflicts(turn);
    if let Some(known) = known {
        if let Some(work) = &known.returned.work {
            work.announce_again(turn).await;
        }
        known.record(turn, is_whole, choices).await?;
    }
    if is_whole {
        drop_stash(git, layout, stash).await?;
    }
    forget(turn);
    Ok(ChangeOutcome::done(!is_whole))
}

/// Vero se nella cartella c'è ancora tutto ciò che è tornato. Ricominciando da capo dal terminale, con
/// `git reset --hard` o passando a un altro branch, le modifiche restano solo nello stash.
async fn is_all_there(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    known: Option<&Returning>,
) -> Result<bool, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let names = stash_files(git.reader(), layout, stash).await?;
    let names = names.iter().map(String::as_str);
    for path in parse_all(names.clone())? {
        // Abbandonando il pull i conflitti si chiudono prima di togliere i loro segni: se Talea si è chiusa lì, sembrano
        // risolti.
        if has_conflict_markers(layout, &path)? {
            return Ok(false);
        }
    }
    let mut gone: Vec<_> = names.collect();
    // Se i conflitti sono spariti senza che nessuno li risolvesse, l'utente ha ricominciato da capo: ciò che è cambiato
    // può averlo scritto dopo.
    if !status.resolved.is_empty() {
        let changed = ChangedFiles::of(status).all();
        gone.retain(|name| !changed.contains(name));
        // Di un file si può aver scelto proprio la versione arrivata, e allora è quella registrata.
        let registered = read_registered(git.reader(), layout, "HEAD", &gone).await?;
        let chosen = ChosenVersions::read(layout);
        gone.retain(|name| !chosen.is_still(name, registered.get(*name)));
    }
    let mut gone = parse_all(gone)?;
    if gone.is_empty() {
        return Ok(true);
    }
    if let Some(left) = known.and_then(|known| known.left.as_ref()) {
        // Un collega può aver fatto le stesse modifiche: allora non ce ne sono già da quando sono tornate.
        let moved = left.now(turn).await?.unlike(left, left);
        gone.retain(|path| moved.contains(path));
    }
    Ok(find_absent(git, layout, stash, gone).await?.is_empty())
}

impl Returning {
    /// Rende annullabile l'operazione, modifiche comprese.
    async fn record(
        self,
        turn: &ChangeTurn,
        is_stash_gone: bool,
        holds_choices: bool,
    ) -> Result<(), OperationError> {
        let Some((label, mut actions)) = self.operation else {
            return Ok(());
        };
        let Returned {
            stash,
            work,
            also_changed,
        } = self.returned;
        if let Some(work) = work {
            let back = WorkReturn::prepare(turn, work, also_changed).await?;
            let back = back.with_choices(holds_choices);
            actions.push(Inverse::RestoreWork(Box::new(back)));
            if !is_stash_gone {
                actions.push(Inverse::DropStash { stash });
            }
        }
        record_step(turn, label, actions);
        Ok(())
    }
}

/// L'appunto, se il ritorno di queste modifiche è ancora in pausa.
async fn read_pause(turn: &ChangeTurn, stash: CommitId) -> Result<ReturningStash, OperationError> {
    let returning = read_returning(turn.git().reader(), turn.layout()).await?;
    let returning = returning.filter(|returning| returning.stash == stash);
    returning.ok_or_else(|| {
        let detail = "these changes are no longer coming back";
        OperationError::new(ErrorCode::NothingPaused, detail)
    })
}

/// File che lo stash contiene, e quelli che il suo ritorno ha cambiato altrove.
async fn returned_files(
    turn: &ChangeTurn,
    stash: CommitId,
    returned: Option<&Returned>,
) -> Result<Option<ChosenFiles>, OperationError> {
    let names = stash_files(turn.git().reader(), turn.layout(), stash).await?;
    let also = returned.and_then(|returned| returned.also_changed.as_ref());
    let also = also.into_iter().flat_map(ChosenFiles::names);
    let names: BTreeSet<_> = names.iter().map(String::as_str).chain(also).collect();
    choose(names)
}

/// Il ritorno non è più in pausa.
fn forget(turn: &ChangeTurn) {
    forget_returning(turn.layout());
    turn.repository().returning().forget();
}
