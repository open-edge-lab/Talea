//! Il posto per uno stash che torna: git non scrive dove un file c'è già, nemmeno se contiene proprio ciò che lui
//! rimetterebbe.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Clearing, Stamps, clear_files, read_commit, read_merge_bases, read_registered, read_touched,
    staged_as_in, written_from,
};

use super::applying::versions_in;
use crate::changes::ChangeTurn;
use crate::changes::local_work::{announced_files, parse_all};

/// Toglie dalla cartella i file che contengono già ciò che lo stash rimetterà: git si rifiuterebbe di
/// scriverci sopra. Succede se Talea si è chiusa mentre metteva da parte delle modifiche.
pub async fn make_way_for(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    files: BTreeSet<&str>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let mut files = parse_all(files)?;
    let seen = Stamps::of(layout, &files);
    // In stage può esserci una versione che nello stash manca: allora decide l'utente. Se invece non ce n'è nessuna,
    // Talea si è chiusa dopo averlo già ripulito.
    let staged = staged_as_in(git.reader(), layout, &format!("{stash}^2"), &files).await?;
    let announced = announced_files(&status.unstaged);
    let changed: BTreeSet<_> = status.staged.iter().map(|it| it.path.as_str()).collect();
    files.retain(|path| {
        let is_free = !changed.contains(path.as_str()) || announced.contains(path.as_str());
        is_free || staged.contains(path)
    });
    let [merged, new] = versions_in(stash);
    let merged = written_from(git, layout, &merged, files.clone()).await;
    let merged = merged.unwrap_or_default();
    files.retain(|path| !merged.contains(path));
    // Quelli nuovi git li riscrive interi. Uno stash ha un commit per loro solo se ce ne sono.
    let new = written_from(git, layout, &new, files).await;
    let mut same = written_again(turn, status, stash, merged).await?;
    same.extend(new.unwrap_or_default());
    match ChosenFiles::try_from(same.into_iter().collect::<Vec<_>>()) {
        Ok(same) => Ok(clear_files(git, layout, &same, &seen, Clearing::AllOrNone).await?),
        Err(_) => Ok(()),
    }
}

/// Fra i file che contengono già ciò che c'è nello stash, quelli che git riscriverà senza perdere nulla. Lo stash può
/// partire da un commit che poi l'utente ha annullato: le righe di quel commit sono solo nella cartella, e git
/// rimetterebbe soltanto le altre.
async fn written_again(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    mut files: BTreeSet<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, OperationError> {
    if files.is_empty() {
        return Ok(files);
    }
    let (git, layout) = (turn.git().reader(), turn.layout());
    let base = read_commit(git, layout, stash).await?.parents;
    let (Some(base), Some(head)) = (base.first().copied(), status.head.commit()) else {
        return Ok(BTreeSet::new());
    };
    // Da lì il branch è solo andato avanti: ciò che manca lo ha tolto un commit di dopo.
    if base == head || read_merge_bases(git, layout, base).await? == [base] {
        return Ok(files);
    }
    let removed = read_touched(git, layout, Some(base), stash).await?.removed;
    let names = files.iter().map(RepositoryPath::as_str);
    let names: Vec<_> = names.chain(removed.iter().map(String::as_str)).collect();
    let base = base.to_string();
    let (before, now) = tokio::try_join!(
        read_registered(git, layout, &base, &names),
        read_registered(git, layout, "HEAD", &names),
    )?;
    let is_same = |name: &str| before.get(name) == now.get(name);
    // Uno che il commit di partenza non ha può essersi chiamato in un altro modo: git ci unirebbe anche ciò che è
    // cambiato con il nome di prima.
    let can_be_moved = removed.iter().any(|name| !is_same(name));
    files.retain(|path| {
        let is_known = before.contains_key(path.as_str());
        is_same(path.as_str()) && (is_known || !can_be_moved)
    });
    Ok(files)
}
