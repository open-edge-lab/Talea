//! Ciò che l'utente ha fatto durante una pausa, e che non riguarda l'operazione. Saltando un commit o
//! abbandonando tutto, git porterebbe via anche questo.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, OperationError, PausedOperation, WorkTreeStatus};
use talea_git::{
    StagedFiles, Touched, read_commit, read_incoming, read_merge_base, read_touched, unstage_files,
};

use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, choose};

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
    let Some(touched) = touched_by(turn, paused).await? else {
        // Non si sa che cosa stesse applicando: tutto può venire da lì.
        return Ok(None);
    };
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
    let loose = status.unstaged.iter().map(|file| &file.path);
    let loose: Vec<_> = loose.chain(&status.untracked).collect();
    if loose.is_empty() || status.head.commit().is_none() {
        return Ok(Vec::new());
    }
    let Some(touched) = touched_by(turn, paused).await? else {
        return Ok(Vec::new());
    };
    let left_out = loose
        .into_iter()
        .filter(|name| touched.brought.contains(*name));
    Ok(left_out.cloned().collect())
}

async fn touched_by(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<Option<Touched>, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    Ok(match paused {
        PausedOperation::Merge { commit, .. } => {
            let base = read_merge_base(git, layout, *commit).await?;
            Some(read_touched(git, layout, base, *commit).await?)
        }
        PausedOperation::Revert {
            commit: Some(commit),
            ..
        } => {
            // Le stesse modifiche, al contrario: ciò che aveva tolto torna.
            let details = read_commit(git, layout, *commit).await?;
            match details.parents.first() {
                Some(parent) => Some(read_touched(git, layout, Some(*commit), *parent).await?),
                None => None,
            }
        }
        _ => match read_incoming(git, layout).await {
            Some(commit) => Some(read_touched(git, layout, None, commit).await?),
            None => None,
        },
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
