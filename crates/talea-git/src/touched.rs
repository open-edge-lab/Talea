//! File che un'operazione in pausa può aver cambiato.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

use crate::commit::read_commit;
use crate::comparison::compare;
use crate::error::GitError;
use crate::runner::Git;

/// File che può aver cambiato un'operazione in pausa.
#[derive(Debug, Default)]
pub struct Touched {
    /// Aggiunti o modificati.
    pub brought: BTreeSet<String>,
    pub removed: BTreeSet<String>,
}

impl Touched {
    pub fn contains(&self, name: &str) -> bool {
        self.brought.contains(name) || self.removed.contains(name)
    }
}

/// File che può aver cambiato un'operazione che applica al commit corrente ciò che è cambiato fra `from` e
/// `to`. Senza `from` sono i cambiamenti di `to`.
///
/// Se in una delle due storie un file ha preso un altro nome, i cambiamenti finiscono lì: si contano quindi
/// anche i nomi che esistono da una parte sola.
pub async fn read_touched(
    git: &Git,
    repository: &RepositoryLayout,
    from: Option<CommitId>,
    to: CommitId,
) -> Result<Touched, GitError> {
    let from = match from {
        Some(from) => Some(from),
        None => read_commit(git, repository, to)
            .await?
            .parents
            .first()
            .copied(),
    };
    let to = to.to_string();
    let across = compare(git, repository, "HEAD", &to).await?;
    let mut touched = Touched {
        brought: across.added,
        removed: across.removed,
    };
    // Il primo commit di una storia porta tutti i suoi file.
    if let Some(from) = from {
        let change = compare(git, repository, &from.to_string(), &to).await?;
        touched
            .brought
            .extend(change.added.into_iter().chain(change.changed));
        touched.removed.extend(change.removed);
    } else {
        touched.brought.extend(across.changed);
    }
    Ok(touched)
}
