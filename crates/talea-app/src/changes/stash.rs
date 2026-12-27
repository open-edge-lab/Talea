//! Modifiche messe da parte dall'utente.

use std::collections::BTreeSet;

use talea_core::{ChangeKind, ChosenFiles, CommitId, ErrorCode, OperationError, WorkTreeStatus};
use talea_git::{
    Clearing, GitError, Rewrite, Stamps, apply_stash, clear_files, drop_stash, is_work_file,
    known_contents, read_references, read_status, registered_names, staged_as_in, stash_files,
    write_from_stash, written_from,
};

use super::ChangeTurn;
use super::attempt::refuse_if_paused;
use super::local_work::{ChangedFiles, LocalWork, Scope, announced_files, choose, parse_all};
use super::moving::ChangeOutcome;
use super::parking::{self, forget_left_behind};
use super::work_return::{WorkReturn, changed_since};
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Mette da parte tutte le modifiche locali, anche ai file nuovi.
pub async fn stash_everything(
    turn: &ChangeTurn,
    message: Option<&str>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    refuse_if_paused(&status)?;
    let files = choose(ChangedFiles::of(&status).all())?;
    let stashed = parking::stash_files(turn, &status, files, message).await?;
    let (files, before, stash) = stashed.ok_or_else(|| {
        let detail = "there are no local changes to put aside";
        OperationError::new(ErrorCode::NothingToStash, detail)
    })?;
    let clearing = Clearing::AllOrNone;
    if let Err(error) = clear_files(git, layout, &files, before.stamps(), clearing).await {
        // Se la copia era vecchia i file sono rimasti dov'erano.
        let is_touched = !matches!(error, GitError::Outdated { .. });
        if !before.undo_clearing(turn, |_| is_touched).await? {
            return Err(parking::stashed(&error.to_string()));
        }
        drop_stash(git, layout, stash).await?;
        return Err(error.into());
    }
    let back = WorkReturn::after_git(turn, before, None).await?;
    let back = Inverse::RestoreWork(Box::new(back));
    let actions = vec![back, Inverse::DropStash { stash }];
    record(turn, UndoLabel::Stashed, actions);
    Ok(())
}

/// Rimette al loro posto delle modifiche, che restano anche da parte.
pub async fn apply_kept_stash(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<ChangeOutcome, OperationError> {
    let (outcome, actions) = apply(turn, stash).await?;
    record(turn, UndoLabel::StashApplied, actions);
    Ok(outcome)
}

/// Rimette al loro posto delle modifiche e le toglie dall'elenco. Ci restano se vanno in conflitto, o se non
/// si può rimettere in stage ciò che lo era.
pub async fn pop_kept_stash(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<ChangeOutcome, OperationError> {
    let message = message_of(turn, stash).await?;
    let (outcome, mut actions) = apply(turn, stash).await?;
    if outcome == ChangeOutcome::DONE {
        drop_stash(turn.git(), turn.layout(), stash).await?;
        // Prima di tutto, tornando indietro: se qualcosa va storto le modifiche sono di nuovo lì.
        actions.insert(0, Inverse::StoreStash { stash, message });
    }
    if !actions.is_empty() {
        // L'utente le ha riprese, anche se restano dei conflitti da risolvere.
        forget_left_behind(turn.layout(), stash);
    }
    record(turn, UndoLabel::StashPopped, actions);
    Ok(outcome)
}

pub async fn drop_kept_stash(turn: &ChangeTurn, stash: CommitId) -> Result<(), OperationError> {
    let message = message_of(turn, stash).await?;
    drop_stash(turn.git(), turn.layout(), stash).await?;
    let back = Inverse::StoreStash { stash, message };
    record(turn, UndoLabel::StashDropped, vec![back]);
    Ok(())
}

/// Senza azioni non è cambiato nulla, e non c'è nulla da annullare.
fn record(turn: &ChangeTurn, label: UndoLabel, actions: Vec<Inverse>) {
    if !actions.is_empty() {
        turn.journal().record(UndoStep::new(label, actions));
    }
}

async fn apply(
    turn: &ChangeTurn,
    stash: CommitId,
) -> Result<(ChangeOutcome, Vec<Inverse>), OperationError> {
    let status = read_status(turn.git().reader(), turn.layout()).await?;
    refuse_if_paused(&status)?;
    let applied = apply_on_top(turn, &status, stash).await?;
    let outcome = match &applied.outcome {
        Ok(Rewrite::Done) => ChangeOutcome::done(!applied.is_whole),
        // Restano nella cartella, da risolvere.
        Ok(Rewrite::Conflicts) => ChangeOutcome::Conflicts,
        refusal => {
            let refusal = match refusal {
                Ok(Rewrite::Blocked { files }) => Ok(ChangeOutcome::Blocked {
                    files: files.clone(),
                }),
                Ok(_) => Ok(ChangeOutcome::Unchanged),
                Err(error) => Err(error.clone()),
            };
            applied.take_away(turn).await?;
            return refusal.map(|outcome| (outcome, Vec::new()));
        }
    };
    let actions = match applied.before {
        Some(before) => {
            let back = WorkReturn::after_git(turn, before, applied.also_changed).await?;
            vec![Inverse::RestoreWork(Box::new(back))]
        }
        None => Vec::new(),
    };
    Ok((outcome, actions))
}

/// Com'è andato il ritorno di uno stash, e com'era la cartella prima.
#[derive(Debug)]
pub struct Applied {
    pub outcome: Result<Rewrite, OperationError>,
    /// Falso se non è tornato in stage ciò che di un file era diverso da quello sul disco.
    pub is_whole: bool,
    /// Manca se non c'era nulla da rimettere.
    pub before: Option<LocalWork>,
    /// File cambiati fuori da quelli dello stash: succede se nel frattempo hanno preso un altro nome.
    pub also_changed: Option<ChosenFiles>,
    /// Quando li si è guardati.
    seen: Stamps,
}

/// Applica uno stash alla cartella di lavoro com'è adesso, cioè come dice `status`, anche se ha altre
/// modifiche.
pub async fn apply_on_top(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
) -> Result<Applied, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let incoming = stash_files(git.reader(), layout, stash).await?;
    let changed = ChangedFiles::of(status).all();
    let files = incoming.iter().map(String::as_str);
    let both: BTreeSet<_> = files
        .clone()
        .filter(|name| changed.contains(name))
        .collect();
    let before = match choose(files.chain(changed))? {
        Some(files) => Some(LocalWork::keep(turn, files, Scope::FilesAndStage(status)).await?),
        None => None,
    };
    make_way_for(turn, status, stash, both).await?;
    let (mut outcome, mut is_whole) = match apply_stash(git, layout, stash).await {
        Ok(reapplied) => (Ok(reapplied.rewrite), reapplied.is_whole),
        Err(error) => (Err(OperationError::from(error)), true),
    };
    if let Ok(Rewrite::Unsure { reason }) = outcome {
        outcome = Err(OperationError::new(ErrorCode::FileNotWritable, reason));
    }
    let mut after = read_status(git.reader(), layout).await?;
    if outcome == Ok(Rewrite::Done)
        && let Some(lost) = lost_among(&after, &incoming, stash, turn).await?
    {
        write_from_stash(git, layout, stash, &lost).await?;
        after = read_status(git.reader(), layout).await?;
        is_whole &= lost_among(&after, &incoming, stash, turn).await?.is_none();
    }
    if matches!(outcome, Ok(Rewrite::Done | Rewrite::Conflicts))
        && let Some(work) = turn.repository().exact_copies().of(stash)
    {
        // Filtri e fine riga possono aver cambiato i byte: dove non si è unito nulla tornano quelli di prima.
        work.put_exact_back(turn, &versions_in(stash)).await;
    }
    let known = before.as_ref().map(LocalWork::files);
    let also_changed = changed_since(&after, status, known)?;
    let seen = also_changed.iter().flat_map(ChosenFiles::iter);
    Ok(Applied {
        outcome,
        is_whole,
        seen: Stamps::of(layout, seen),
        also_changed: written_by_git(turn, &after, also_changed).await?,
        before,
    })
}

/// Fra i file cambiati mentre git rimetteva uno stash, quelli che può aver cambiato lui: se nel frattempo hanno preso
/// un altro nome le modifiche vanno lì. Quelli nuovi, e quelli con un contenuto che non conosce, sono dell'utente.
async fn written_by_git(
    turn: &ChangeTurn,
    after: &WorkTreeStatus,
    files: Option<ChosenFiles>,
) -> Result<Option<ChosenFiles>, OperationError> {
    let Some(files) = files else {
        return Ok(None);
    };
    let (git, layout) = (turn.git(), turn.layout());
    let new = ChangedFiles::of(after).new;
    let tracked = files.iter().filter(|path| !new.contains(path.as_str()));
    let (present, missing): (Vec<_>, Vec<_>) = tracked
        .cloned()
        .partition(|path| is_work_file(layout, path));
    let known = known_contents(git, layout, present).await?;
    Ok(ChosenFiles::try_from(known.into_iter().chain(missing).collect::<Vec<_>>()).ok())
}

/// Commit con i contenuti di uno stash. Il secondo c'è solo se fra le modifiche ci sono dei file nuovi.
fn versions_in(stash: CommitId) -> [String; 2] {
    [stash.to_string(), format!("{stash}^3")]
}

/// Toglie dalla cartella i file che contengono già ciò che lo stash rimetterà: git si rifiuterebbe di
/// scriverci sopra. Succede se Talea si è chiusa mentre metteva da parte delle modifiche.
async fn make_way_for(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    files: BTreeSet<&str>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let mut files = parse_all(files)?;
    let seen = Stamps::of(layout, &files);
    // In stage può esserci una versione che nello stash manca: allora decide l'utente.
    let staged = staged_as_in(git.reader(), layout, &format!("{stash}^2"), &files).await?;
    let announced = announced_files(&status.unstaged);
    files.retain(|path| staged.contains(path) || announced.contains(path.as_str()));
    let mut same = Vec::new();
    for commit in versions_in(stash) {
        if files.is_empty() {
            break;
        }
        let known = written_from(git, layout, &commit, files.clone()).await;
        let known = known.unwrap_or_default();
        files.retain(|path| !known.contains(path));
        same.extend(known);
    }
    match ChosenFiles::try_from(same) {
        Ok(same) => Ok(clear_files(git, layout, &same, &seen, Clearing::AllOrNone).await?),
        Err(_) => Ok(()),
    }
}

/// File che lo stash doveva rimettere, e che git ha invece tolto. Nessuno, quasi sempre.
async fn lost_among(
    after: &WorkTreeStatus,
    incoming: &BTreeSet<String>,
    stash: CommitId,
    turn: &ChangeTurn,
) -> Result<Option<ChosenFiles>, OperationError> {
    let deleted = after.unstaged.iter();
    let deleted = deleted.filter(|file| file.change == ChangeKind::Deleted);
    let deleted = deleted.map(|file| file.path.as_str());
    let deleted: Vec<_> = deleted.filter(|name| incoming.contains(*name)).collect();
    if deleted.is_empty() {
        return Ok(None);
    }
    // Fra le modifiche può esserci proprio la sua eliminazione.
    let kept = registered_names(turn.git().reader(), turn.layout(), stash, &deleted).await?;
    choose(kept.iter().map(String::as_str))
}

impl Applied {
    /// Toglie ciò che git può aver scritto prima di fermarsi: tutto torna com'era.
    pub async fn take_away(self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let cleared = match &self.also_changed {
            Some(files) => {
                clear_files(git, layout, files, &self.seen, Clearing::WhatIsPossible).await
            }
            None => Ok(()),
        };
        // Uno che non si è potuto togliere non deve impedire agli altri di tornare.
        let back = match &self.before {
            Some(before) => before.put_back_over(turn).await,
            None => Ok(()),
        };
        back.and(cleared.map_err(Into::into))
    }
}

/// Descrizione con cui lo stash compare nell'elenco: serve per rimettercelo.
async fn message_of(turn: &ChangeTurn, stash: CommitId) -> Result<String, OperationError> {
    let references = read_references(turn.git().reader(), turn.layout()).await?;
    let mut stashes = references.stashes.into_iter();
    let known = stashes.find(|known| known.commit == stash);
    known.map(|known| known.message).ok_or_else(|| {
        let detail = format!("{stash} is no longer among the stashes");
        OperationError::new(ErrorCode::FilesChanged, detail)
    })
}
