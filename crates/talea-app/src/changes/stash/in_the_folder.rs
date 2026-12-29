//! Uno stash che nella cartella c'è già, per intero o in parte.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath};
use talea_git::{
    Clearing, StagedFiles, Stamps, checked_out_from, clear_files, is_missing, is_work_file,
    read_commit, read_touched, registered_names, stash_files,
};

use super::applying::versions_in;
use crate::changes::ChangeTurn;
use crate::changes::local_work::parse_all;

/// Vero se nella cartella ci sono già tutte le modifiche di uno stash, identiche. Nel dubbio è falso.
pub async fn is_in_the_folder(turn: &ChangeTurn, stash: CommitId) -> Result<bool, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let names = stash_files(git.reader(), layout, stash).await?;
    let base = read_commit(git.reader(), layout, stash).await?.parents;
    let changed = read_touched(git.reader(), layout, base.first().copied(), stash).await?;
    let names = names.iter().map(String::as_str);
    let (removed, written): (Vec<_>, Vec<_>) =
        names.partition(|name| changed.removed.contains(*name));
    let mut files = parse_all(written)?;
    for commit in versions_in(stash) {
        let known = checked_out_from(git, layout, &commit, files.clone()).await;
        let known = known.unwrap_or_default();
        files.retain(|path| !known.contains(path));
    }
    let removed = parse_all(removed)?;
    Ok(files.is_empty() && !removed.iter().any(|path| is_work_file(layout, path)))
}

/// Completa ciò che Talea stava facendo se si è chiusa mentre metteva da parte delle modifiche: i file che aveva già
/// spostato tornano come nell'ultimo commit. Se no sembrerebbero eliminati dall'utente, e un commit li toglierebbe a
/// tutti. Ciò che contenevano è nello stash.
pub async fn replace_taken_away(turn: &ChangeTurn, stash: CommitId) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let known = stash_files(git.reader(), layout, stash).await?;
    let Some(taken) = missing_among(&known, stash, turn).await? else {
        return Ok(());
    };
    // Uno che compare adesso lo ha scritto l'utente.
    let seen = Stamps::of(layout, taken.iter());
    Ok(clear_files(git, layout, &taken, &seen, Clearing::WhatIsPossible).await?)
}

/// File che uno stash registra, e che lo stage conosce, ma che sul disco non ci sono.
async fn missing_among(
    names: &BTreeSet<String>,
    stash: CommitId,
    turn: &ChangeTurn,
) -> Result<Option<ChosenFiles>, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let mut files = parse_all(names.iter().map(String::as_str))?;
    files.retain(|path| is_missing(layout, path));
    let Ok(missing) = ChosenFiles::try_from(files) else {
        return Ok(None);
    };
    let names: Vec<_> = missing.names().collect();
    let (staged, kept) = tokio::try_join!(
        StagedFiles::read(git, layout, &missing),
        // Fra le modifiche può esserci proprio la sua eliminazione.
        registered_names(git, layout, stash, &names),
    )?;
    let is_known = |path: &&RepositoryPath| {
        staged.contains(path) && kept.iter().any(|name| name == path.as_str())
    };
    let known: Vec<_> = missing.iter().filter(is_known).cloned().collect();
    Ok(ChosenFiles::try_from(known).ok())
}
