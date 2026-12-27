//! File scritti con le regole di altri commit. Come git scrive un file, per esempio con quali fine riga, lo dice
//! `.gitattributes`; quando quello cambia però git riscrive solo i file di cui cambia il contenuto.

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath};
use talea_git::{
    Arrival, Clearing, Stamps, checked_out_from, clear_files, is_work_file, read_arriving,
    read_difference, read_head, read_status,
};

use super::ChangeTurn;
use super::local_work::{ChangedFiles, parse_all};

/// Da chiamare dopo essere tornati indietro da un altro commit. Un rebase riscrive anche i file dei commit che riapplica, con
/// le regole di quelli arrivati: il loro contenuto è lo stesso, e git li lascerebbe così.
pub async fn write_by_own_rules(turn: &ChangeTurn, left: CommitId) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let Some(now) = read_head(git.reader(), layout).await?.commit() else {
        return Ok(());
    };
    let changed = read_difference(git.reader(), layout, left, now).await?;
    if !changed.iter().any(|name| is_rule(name)) {
        return Ok(());
    }
    let own = Arrival::Replay {
        onto: left.to_string(),
    };
    let own = read_arriving(git.reader(), layout, &[own]).await;
    let status = read_status(git.reader(), layout).await?;
    let local = ChangedFiles::of(&status).all();
    let same = own.iter().flatten().map(String::as_str);
    let same = same.filter(|name| !changed.contains(*name) && !local.contains(name));
    let mut files = parse_all(same)?;
    files.retain(|path| is_work_file(layout, path));
    let seen = Stamps::of(layout, &files);
    let right = checked_out_from(git, layout, "HEAD", files.clone()).await?;
    let wrong: Vec<RepositoryPath> = files
        .into_iter()
        .filter(|path| !right.contains(path))
        .collect();
    if let Ok(wrong) = ChosenFiles::try_from(wrong) {
        clear_files(git, layout, &wrong, &seen, Clearing::WhatIsPossible).await?;
    }
    Ok(())
}

fn is_rule(name: &str) -> bool {
    name.rsplit('/').next() == Some(".gitattributes")
}
