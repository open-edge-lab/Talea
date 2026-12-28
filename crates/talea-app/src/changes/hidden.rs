//! File di cui l'utente ha chiesto a git di non guardare le modifiche (`skip-worktree`, `assume-unchanged`). Nello
//! stato non compaiono e uno stash non li contiene: chi riscrive dei file deve ricordarsene da sé.

use std::collections::{BTreeSet, HashMap};

use talea_core::{ChosenFiles, ErrorCode, OperationError, RepositoryPath};
use talea_git::{find_obstructed, is_missing, is_work_file, read_hidden, same_as_staged};

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope, parse_all};

/// File nascosti a git. Con uno sparse checkout sono anche tutti quelli che non ci sono, e non contano.
#[derive(Debug, Default)]
struct Hidden {
    present: Vec<RepositoryPath>,
    /// Quelli al cui posto c'è altro: una cartella, un altro repository, o un file al posto della loro cartella.
    replaced: Vec<RepositoryPath>,
}

impl Hidden {
    async fn read(turn: &ChangeTurn) -> Result<Self, OperationError> {
        let layout = turn.layout();
        let names = read_hidden(turn.git().reader(), layout).await?;
        // Possono essere centinaia di migliaia: dove manca la cartella non si cercano uno per uno.
        let mut folders = HashMap::new();
        let mut may_be_there = |name: &str| {
            let Some((folder, _)) = name.rsplit_once('/') else {
                return true;
            };
            let is_there = || {
                let path = RepositoryPath::parse(folder);
                path.is_none_or(|path| !is_missing(layout, &path))
            };
            *folders.entry(folder.to_owned()).or_insert_with(is_there)
        };
        let names = names.iter().map(String::as_str);
        let mut hidden = Self::default();
        for path in parse_all(names.filter(|name| may_be_there(name)))? {
            if is_work_file(layout, &path) {
                hidden.present.push(path);
            } else if find_obstructed(layout, [&path]).is_some() {
                hidden.replaced.push(path);
            }
        }
        Ok(hidden)
    }
}

/// Quelli che contengono davvero delle modifiche. Gli altri possono essere come li ha appena scritti un'operazione: una
/// copia rimessa dopo sembrerebbe una modifica, che né git né Talea mostrano.
pub async fn changed_hidden(turn: &ChangeTurn) -> Result<Vec<RepositoryPath>, OperationError> {
    let Hidden { present, .. } = Hidden::read(turn).await?;
    changed_among(turn, present).await
}

async fn changed_among(
    turn: &ChangeTurn,
    mut files: Vec<RepositoryPath>,
) -> Result<Vec<RepositoryPath>, OperationError> {
    if !files.is_empty() {
        let same = same_as_staged(turn.git(), turn.layout(), files.clone()).await?;
        files.retain(|path| !same.contains(path));
    }
    Ok(files)
}

/// Copia delle loro modifiche: tornando indietro git li riscrive senza avvisare. Si rifiuta se al posto di uno c'è
/// altro, che git cancellerebbe.
pub async fn keep_hidden(turn: &ChangeTurn) -> Result<Option<LocalWork>, OperationError> {
    let Hidden { present, replaced } = Hidden::read(turn).await?;
    refuse_if_any(replaced.iter().map(RepositoryPath::as_str))?;
    match ChosenFiles::try_from(changed_among(turn, present).await?) {
        Ok(files) => Ok(Some(LocalWork::keep(turn, files, Scope::Files).await?)),
        Err(_) => Ok(None),
    }
}

/// Rifiuto, se fra i file d'intralcio ce n'è di nascosti: nemmeno Talea può metterli da parte.
pub async fn refuse_hidden(turn: &ChangeTurn, in_the_way: &[String]) -> Result<(), OperationError> {
    let Hidden { present, replaced } = Hidden::read(turn).await?;
    let hidden = present.iter().chain(&replaced);
    let hidden: BTreeSet<_> = hidden.map(RepositoryPath::as_str).collect();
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
