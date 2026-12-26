//! Ciò che l'utente ha fatto durante una pausa, e che non riguarda l'operazione. Saltando un commit o
//! abbandonando tutto, git porterebbe via anche questo.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ChosenFiles, OperationError, PausedOperation, RepositoryPath, WorkTreeStatus,
};
use talea_git::{
    StagedFiles, Touched, is_work_file, read_commit, read_current, read_hidden, read_merge_base,
    read_patched, read_touched, unstage_files,
};

use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, LocalWork, Scope, choose, parse_all};

/// Modifiche in stage che l'operazione non ha portato: git le toglierebbe insieme alle sue.
pub async fn staged_by_user(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    status: &WorkTreeStatus,
) -> Result<Option<ChosenFiles>, OperationError> {
    // Senza commit non c'è nulla a cui tornare: ciò che è in stage è tutto dell'operazione.
    if status.staged.is_empty() || status.head.commit().is_none() {
        return Ok(None);
    }
    let touched = touched_by(turn, paused).await?;
    let staged = WorkTreeStatus {
        unstaged: Vec::new(),
        untracked: Vec::new(),
        conflicted: Vec::new(),
        ..status.clone()
    };
    let staged = ChangedFiles::of(&staged).tracked.into_iter();
    // Un conflitto risolto viene sempre dall'operazione, anche se il file ha cambiato nome.
    let resolved: BTreeSet<_> = status.resolved.iter().map(|it| it.path.as_str()).collect();
    choose(staged.filter(|name| !touched.contains(name) && !resolved.contains(name)))
}

/// File portati da un'operazione che crea un commit solo, e che nel frattempo l'utente ha modificato o tolto
/// dallo stage. Concludendola così, il commit perderebbe proprio ciò che doveva portare.
pub async fn left_out_of_commit(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    status: &WorkTreeStatus,
) -> Result<Vec<String>, OperationError> {
    if (status.unstaged.is_empty() && status.untracked.is_empty()) || status.head.commit().is_none()
    {
        return Ok(Vec::new());
    }
    if matches!(paused, PausedOperation::ApplyPatches { .. }) {
        // Quali file riguardi una patch lo si sa solo dai loro nomi: a rifiutarsi ci pensa git.
        return Ok(Vec::new());
    }
    let touched = touched_by(turn, paused).await?;
    // Di un file eliminato lo stage non sa più nulla: se ne esiste uno nuovo con quel nome è dell'utente.
    let changed = status.unstaged.iter().map(|file| &file.path);
    let changed = changed.filter(|name| touched.contains(name));
    let new = status.untracked.iter();
    let new = new.filter(|name| touched.brought.contains(*name));
    Ok(changed.chain(new).cloned().collect())
}

/// File che l'operazione ha eliminato e che nel frattempo qualcuno ha riscritto. Tornando indietro git li
/// sostituirebbe, e se sono ignorati lo farebbe in silenzio.
pub fn recreated(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    own: Option<&ChosenFiles>,
) -> Vec<String> {
    let own: BTreeSet<_> = own.into_iter().flat_map(ChosenFiles::names).collect();
    let deleted = status.staged.iter().filter_map(|file| match &file.change {
        ChangeKind::Deleted => Some(&file.path),
        ChangeKind::Renamed { from } => Some(from),
        _ => None,
    });
    let is_there = |name: &&String| {
        let path = RepositoryPath::parse(name.as_str());
        !own.contains(name.as_str()) && path.is_some_and(|path| is_work_file(turn.layout(), &path))
    };
    deleted.filter(is_there).cloned().collect()
}

/// File portati dall'operazione e modificati anche dopo. Saltando il commit git si ferma lì davanti, senza dire
/// quali sono.
pub fn changed_twice(status: &WorkTreeStatus, own: Option<&ChosenFiles>) -> Vec<String> {
    let own: BTreeSet<_> = own.into_iter().flat_map(ChosenFiles::names).collect();
    let staged: BTreeSet<_> = status.staged.iter().map(|file| &file.path).collect();
    let changed = status.unstaged.iter().map(|file| &file.path);
    let changed = changed.filter(|name| staged.contains(name) && !own.contains(name.as_str()));
    changed.cloned().collect()
}

/// Copia dei file di cui git non mostra le modifiche: un rebase abbandonato, o un commit saltato, li
/// riscrive senza avvisare.
pub async fn keep_hidden(turn: &ChangeTurn) -> Result<Option<LocalWork>, OperationError> {
    let hidden = read_hidden(turn.git().reader(), turn.layout()).await?;
    let hidden = parse_all(hidden.iter().map(String::as_str))?.into_iter();
    let present = hidden.filter(|path| is_work_file(turn.layout(), path));
    match ChosenFiles::try_from(present.collect::<Vec<_>>()) {
        Ok(files) => Ok(Some(LocalWork::keep(turn, files, Scope::Files).await?)),
        Err(_) => Ok(None),
    }
}

/// File che l'operazione può aver cambiato nel punto in cui si è fermata. Nessuno, se non stava applicando
/// nulla: allora ciò che è in stage lo ha messo l'utente.
async fn touched_by(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<Touched, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let commit = match paused {
        PausedOperation::Merge { commit, .. } => {
            let base = read_merge_base(git, layout, *commit).await?;
            return Ok(read_touched(git, layout, base, *commit).await?);
        }
        PausedOperation::ApplyPatches { .. } => {
            return Ok(read_patched(git, layout).await.unwrap_or_default());
        }
        PausedOperation::Revert { commit, .. } => {
            let Some(commit) = commit else {
                return Ok(Touched::default());
            };
            // Le stesse modifiche, al contrario: ciò che aveva tolto torna.
            let details = read_commit(git, layout, *commit).await?;
            if let Some(parent) = details.parents.first() {
                return Ok(read_touched(git, layout, Some(*commit), *parent).await?);
            }
            Some(*commit)
        }
        PausedOperation::CherryPick { .. } | PausedOperation::Rebase { .. } => {
            read_current(git, layout).await
        }
    };
    Ok(match commit {
        Some(commit) => read_touched(git, layout, None, commit).await?,
        None => Touched::default(),
    })
}

/// Toglie dallo stage le modifiche dell'utente, che così restano nella cartella. Restituisce com'erano, per
/// rimetterle in stage se poi l'operazione resta in pausa.
pub async fn take_out(
    turn: &ChangeTurn,
    files: &ChosenFiles,
) -> Result<StagedFiles, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let staged = StagedFiles::read(git.reader(), layout, files).await?;
    unstage_files(git, layout, files).await?;
    Ok(staged)
}
