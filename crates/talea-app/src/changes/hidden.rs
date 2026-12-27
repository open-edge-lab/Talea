//! File di cui l'utente ha chiesto a git di non guardare le modifiche (`skip-worktree`, `assume-unchanged`). Nello stato
//! non compaiono e uno stash non li contiene: chi riscrive dei file deve ricordarsene da sé.

use std::collections::{BTreeSet, HashMap};

use talea_core::{ChosenFiles, ErrorCode, OperationError, RepositoryPath};
use talea_git::{is_work_file, read_hidden};

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope, parse_all};

/// Quelli che si trovano sul disco. Con uno sparse checkout sono nascosti anche tutti gli altri.
pub async fn read_present(turn: &ChangeTurn) -> Result<Vec<RepositoryPath>, OperationError> {
    let layout = turn.layout();
    let hidden = read_hidden(turn.git().reader(), layout).await?;
    // Allora possono essere centinaia di migliaia: dove manca la cartella non si cercano uno per uno.
    let mut folders = HashMap::new();
    let mut is_in_a_folder = |name: &str| {
        let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
        let is_there = || layout.root().join(folder).is_dir();
        *folders.entry(folder.to_owned()).or_insert_with(is_there)
    };
    let hidden = hidden.iter().map(String::as_str);
    let present = parse_all(hidden.filter(|name| is_in_a_folder(name)))?.into_iter();
    Ok(present.filter(|path| is_work_file(layout, path)).collect())
}

/// Copia di quelli sul disco: tornando indietro git li riscrive senza avvisare.
pub async fn keep_hidden(turn: &ChangeTurn) -> Result<Option<LocalWork>, OperationError> {
    match ChosenFiles::try_from(read_present(turn).await?) {
        Ok(files) => Ok(Some(LocalWork::keep(turn, files, Scope::Files).await?)),
        Err(_) => Ok(None),
    }
}

/// Rifiuto, se fra i file d'intralcio ce n'è di nascosti: nemmeno Talea può metterli da parte.
pub async fn refuse_hidden(turn: &ChangeTurn, in_the_way: &[String]) -> Result<(), OperationError> {
    let hidden = read_present(turn).await?;
    let hidden: BTreeSet<_> = hidden.iter().map(RepositoryPath::as_str).collect();
    let names = in_the_way.iter().map(String::as_str);
    refuse_if_any(names.filter(|name| hidden.contains(name)))
}

/// Come [`refuse_hidden`], quando si sa già quali sono.
pub fn refuse_if_any<'a>(hidden: impl Iterator<Item = &'a str>) -> Result<(), OperationError> {
    let names: Vec<_> = hidden.collect();
    if names.is_empty() {
        return Ok(());
    }
    let detail = format!(
        "git was told to ignore the changes to these files: {}",
        names.join(", ")
    );
    Err(OperationError::new(
        ErrorCode::HiddenChangesInTheWay,
        detail,
    ))
}
