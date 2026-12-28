//! File che un'operazione può aver cambiato, per nome.

use std::collections::BTreeSet;
use std::slice;

use talea_core::{CommitId, RepositoryLayout};

use crate::arrivals::{Arrival, read_arriving};
use crate::commit::COMPARE;
use crate::comparison::{Comparison, compare};
use crate::error::GitError;
use crate::merge::read_merge_bases;
use crate::runner::Git;

/// File che può aver cambiato un'operazione in pausa, o che cambierà un'unione.
#[derive(Debug, Default)]
pub struct Touched {
    /// Aggiunti o modificati, submodule compresi.
    pub brought: BTreeSet<String>,
    pub removed: BTreeSet<String>,
}

impl Touched {
    pub fn contains(&self, name: &str) -> bool {
        self.brought.contains(name) || self.removed.contains(name)
    }

    fn extend(&mut self, other: Self) {
        self.brought.extend(other.brought);
        self.removed.extend(other.removed);
    }

    fn retain(&mut self, is_wanted: impl Fn(&str) -> bool) {
        self.brought.retain(|name| is_wanted(name));
        self.removed.retain(|name| is_wanted(name));
    }
}

impl From<Comparison> for Touched {
    fn from(change: Comparison) -> Self {
        let brought = change.added.into_iter().chain(change.changed);
        Self {
            brought: brought.chain(change.submodules).collect(),
            removed: change.removed,
        }
    }
}

/// Nomi dei file che un'operazione può aver scritto, partendo dal commit corrente. Niente se non si sanno.
///
/// [`read_arriving`] prevede il peggio, e comprende quelli che si trovano solo da una delle due parti. Qui serve il
/// contrario: un file che non c'è fra questi lo ha scritto qualcun altro.
pub async fn read_touched_by(
    git: &Git,
    repository: &RepositoryLayout,
    arrivals: &[Arrival],
) -> Option<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for arrival in arrivals {
        let touched = match arrival {
            Arrival::Merge { commit } => match read_merge_bases(git, repository, *commit).await {
                Ok(bases) => read_touched_by_merge(git, repository, &bases, *commit).await,
                Err(error) => Err(error),
            },
            Arrival::Change { from, to } => {
                let (from, to) = (CommitId::parse(from)?, CommitId::parse(to)?);
                read_touched(git, repository, Some(from), to).await
            }
            other => {
                names.extend(read_arriving(git, repository, slice::from_ref(other)).await?);
                continue;
            }
        };
        match touched {
            Ok(Touched { brought, removed }) => names.extend(brought.into_iter().chain(removed)),
            Err(error) => {
                tracing::warn!(%error, ?arrival, "the files of an operation are unknown");
                return None;
            }
        }
    }
    Some(names)
}

/// File che può cambiare l'unione di un commit in quello corrente. Con più di un commit in comune git tiene conto di
/// tutti. `bases` sono quelli di [`crate::read_merge_bases`].
pub async fn read_touched_by_merge(
    git: &Git,
    repository: &RepositoryLayout,
    bases: &[CommitId],
    commit: CommitId,
) -> Result<Touched, GitError> {
    let to = commit.to_string();
    let changed = async {
        let mut touched = Touched::default();
        if bases.is_empty() {
            touched = read_touched(git, repository, None, commit).await?;
        }
        for base in bases {
            touched.extend(read_touched(git, repository, Some(*base), commit).await?);
        }
        Ok::<_, GitError>(touched)
    };
    // Dove i due branch hanno già lo stesso contenuto non cambia nulla: per esempio se la stessa correzione è in
    // entrambi.
    let different = compare(git, repository, "HEAD", &to);
    let (mut touched, different) = tokio::try_join!(changed, different)?;
    let different = Touched::from(different);
    touched.retain(|name| different.contains(name));
    Ok(touched)
}

/// File che può aver cambiato un'operazione che applica al commit corrente ciò che è cambiato fra `from` e
/// `to`. Senza `from` sono tutti quelli di `to`: comincia lì, o non ha una storia in comune.
///
/// Se nel branch corrente un file ha preso un altro nome, i cambiamenti finiscono lì.
pub async fn read_touched(
    git: &Git,
    repository: &RepositoryLayout,
    from: Option<CommitId>,
    to: CommitId,
) -> Result<Touched, GitError> {
    let to = to.to_string();
    let Some(from) = from else {
        let all = Touched::from(compare(git, repository, "HEAD", &to).await?);
        return Ok(Touched {
            removed: BTreeSet::new(),
            ..all
        });
    };
    let from = from.to_string();
    let (change, renames) = tokio::try_join!(
        compare(git, repository, &from, &to),
        read_renames(git, repository, &from, "HEAD"),
    )?;
    let mut touched = Touched::from(change);
    for (old, new) in renames {
        if touched.contains(&old) {
            touched.brought.insert(new);
        }
    }
    Ok(touched)
}

/// File che fra due commit hanno preso un altro nome: quello di prima e quello di dopo.
pub async fn read_renames(
    git: &Git,
    repository: &RepositoryLayout,
    from: &str,
    to: &str,
) -> Result<Vec<(String, String)>, GitError> {
    let arguments = ["-r", "-z", "--name-status", "-M", "--diff-filter=R"];
    let arguments = arguments.into_iter().chain([from, to, "--"]);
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
    let names = read_patched_names(git, repository).await?;
    Some(Touched {
        brought: names.into_iter().collect(),
        removed: BTreeSet::new(),
    })
}

/// Come [`read_patched`], nell'ordine in cui la patch li nomina.
pub(crate) async fn read_patched_names(
    git: &Git,
    repository: &RepositoryLayout,
) -> Option<Vec<String>> {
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
    Some(names.collect())
}
