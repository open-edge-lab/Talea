//! Un'unione già cominciata, o un'altra operazione in pausa, rifatta da parte per sapere che cosa doveva portare.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

use super::{FIRST_FORESEEING, can_foresee, merge_apart, read_changed};
use crate::error::GitError;
use crate::runner::ChangingGit;
use crate::version::GitVersion;

/// Prima versione a cui si può dire da quale commit sono partite le due parti.
const FIRST_WITH_BASE: GitVersion = GitVersion::new(2, 40, 0);

/// Ciò che porterebbe un'unione.
#[derive(Debug, Clone)]
pub struct Changes {
    /// File che cambierebbe, oltre a quelli in conflitto.
    pub files: BTreeSet<String>,
    pub has_conflicts: bool,
}

/// Che cosa cambierebbe unendo un commit a quello corrente, che è `head`. Niente se questa versione di git non lo sa
/// dire prima.
pub async fn foresee_changes(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    head: CommitId,
    commit: CommitId,
) -> Result<Option<Changes>, GitError> {
    if !can_foresee(git.reader()) {
        return Ok(None);
    }
    let (ours, theirs) = (head.to_string(), commit.to_string());
    let merged = merge_apart(git, repository, None, &ours, &theirs).await?;
    let changed = read_changed(git, repository, &ours, &merged).await?;
    Ok(Some(Changes {
        files: &changed - &merged.conflicts.readable_names(),
        has_conflicts: !merged.is_clean,
    }))
}

/// Cartella con il risultato di un'operazione già cominciata, rifatto da parte: dice che cosa ci ha messo lei,
/// qualunque cosa sia successa dopo. Riporta sul commit corrente, che è `head`, ciò che è cambiato fra `from` e `to`;
/// senza `from` ci unisce `to`. Dove ci sono conflitti contiene i loro segni. Niente se questa versione di git non lo
/// sa fare.
pub async fn remake(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    head: CommitId,
    from: Option<CommitId>,
    to: CommitId,
) -> Result<Option<String>, GitError> {
    let first = from.map_or(FIRST_FORESEEING, |_| FIRST_WITH_BASE);
    if git.reader().version() < first {
        return Ok(None);
    }
    let follows_folders = git.follows_folders();
    // Dal terminale le cartelle rinominate si seguono.
    git.follow_folders();
    let merged = merge_apart(git, repository, from, &head.to_string(), &to.to_string()).await;
    if !follows_folders {
        git.leave_folders();
    }
    Ok(Some(merged?.tree.to_string()))
}
