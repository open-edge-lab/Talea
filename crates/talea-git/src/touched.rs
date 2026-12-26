//! File che un'operazione in pausa può aver cambiato.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

use crate::commit::{COMPARE, read_commit};
use crate::comparison::{Comparison, compare};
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
/// Se nel branch corrente un file ha preso un altro nome, i cambiamenti finiscono lì.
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
    let Some(from) = from else {
        // Il primo commit di una storia porta tutti i suoi file.
        let Comparison { added, changed, .. } = compare(git, repository, "HEAD", &to).await?;
        return Ok(Touched {
            brought: added.into_iter().chain(changed).collect(),
            removed: BTreeSet::new(),
        });
    };
    let from = from.to_string();
    let change = compare(git, repository, &from, &to).await?;
    let mut touched = Touched {
        brought: change.added.into_iter().chain(change.changed).collect(),
        removed: change.removed,
    };
    for (old, new) in read_renames(git, repository, &from).await? {
        if touched.contains(&old) {
            touched.brought.insert(new);
        }
    }
    Ok(touched)
}

/// File che da allora hanno preso un altro nome nel branch corrente: quello di prima e quello di adesso.
async fn read_renames(
    git: &Git,
    repository: &RepositoryLayout,
    from: &str,
) -> Result<Vec<(String, String)>, GitError> {
    let arguments = ["-r", "-z", "--name-status", "-M", "--diff-filter=R"];
    let arguments = arguments.into_iter().chain([from, "HEAD", "--"]);
    let output = git.reading(repository, COMPARE, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    // Per ognuno quanto si somigliano, il vecchio nome e il nuovo.
    let fields: Vec<_> = output.split_terminator('\0').collect();
    let (renames, _) = fields.as_chunks::<3>();
    let renames = renames.iter();
    Ok(renames
        .map(|[_, old, new]| ((*old).to_owned(), (*new).to_owned()))
        .collect())
}

/// File nominati dalla patch che `git am` sta applicando. Niente se non si riesce a leggerla.
pub async fn read_patched(git: &Git, repository: &RepositoryLayout) -> Option<Touched> {
    let patch = repository.git_dir().join("rebase-apply/patch");
    let arguments = ["--numstat".into(), "-z".into(), patch.into_os_string()];
    let output = git
        .reading(repository, "apply", arguments)
        .output()
        .await
        .ok()?;
    let output = String::from_utf8_lossy(&output);
    // Righe aggiunte, righe tolte e nome, separati da un tab.
    let names = output.split_terminator('\0');
    let names = names.filter_map(|line| Some(line.rsplit_once('\t')?.1.to_owned()));
    Some(Touched {
        brought: names.collect(),
        removed: BTreeSet::new(),
    })
}
