//! File di lavoro che un comando sovrascriverebbe senza avvisare.
//!
//! Git protegge i file nuovi, ma per `merge`, `rebase`, `cherry-pick`, `revert` e `reset` quelli ignorati
//! non contano: una configurazione con delle password, un tempo registrata e ora ignorata, verrebbe
//! sostituita in silenzio.

use std::collections::BTreeSet;
use std::path::Path;

use talea_core::{CommitId, RepositoryLayout, RepositoryPath};

use crate::arrivals::Arrival;
use crate::comparison::{Comparison, compare, read_all, read_replayed, read_written};
use crate::error::GitError;
use crate::merge::read_merge_bases;
use crate::runner::Git;
use crate::stash::stash_files;
use crate::work_file::{WorkFile, folded};

/// Nomi dei file che verrebbero sovrascritti, e che l'ultimo commit non contiene.
pub async fn find_overwritten(
    git: &Git,
    repository: &RepositoryLayout,
    arrivals: &[Arrival],
) -> Result<Vec<String>, GitError> {
    let mut found = BTreeSet::new();
    for arrival in arrivals {
        found.extend(match arrival {
            Arrival::Whole { commit } | Arrival::Merged { tree: commit, .. } => {
                in_the_way_of(git, repository, commit).await?
            }
            Arrival::Merge { commit } => in_the_way_of_merge(git, repository, *commit).await?,
            Arrival::Change { from, to } => in_the_way_of_change(git, repository, from, to).await?,
            Arrival::Replay { onto } => {
                let names = read_replayed(git, repository, onto).await?;
                in_the_way_of_each(git, repository, names).await?
            }
            Arrival::Steps { commits, .. } => {
                let names = read_written(git, repository, commits).await?;
                in_the_way_of_each(git, repository, names).await?
            }
            Arrival::Stash { stash } => {
                let names = stash_files(git, repository, *stash).await?;
                in_the_way_of_each(git, repository, names).await?
            }
            Arrival::Files { names } => in_the_way_of_each(git, repository, names.clone()).await?,
            Arrival::Unknown => Vec::new(),
        });
    }
    Ok(found.into_iter().collect())
}

/// Come [`find_overwritten`], se prima di scrivere qualcosa si tolgono alcuni file: il loro posto resta libero, anche quando è
/// una cartella che contiene solo quelli.
pub async fn find_overwritten_after(
    git: &Git,
    repository: &RepositoryLayout,
    arrivals: &[Arrival],
    leaving: &BTreeSet<&str>,
) -> Result<Vec<String>, GitError> {
    let mut found = find_overwritten(git, repository, arrivals).await?;
    if found.is_empty() || leaving.is_empty() {
        return Ok(found);
    }
    let mut gone: BTreeSet<_> = leaving.iter().map(|name| (*name).to_owned()).collect();
    for arrival in arrivals {
        if let Arrival::Whole { commit } = arrival {
            gone.extend(compare(git, repository, "HEAD", commit).await?.removed);
        }
    }
    found.retain(|name| Removed(&gone).leaves_no_room_for(repository.root(), name));
    Ok(found)
}

/// Come [`find_overwritten`], per un branch che non ha ancora commit: non c'è nulla con cui confrontare, e ogni
/// file in arrivo è nuovo.
pub async fn find_overwritten_by_first(
    git: &Git,
    repository: &RepositoryLayout,
    arrivals: &[Arrival],
) -> Result<Vec<String>, GitError> {
    let mut names = BTreeSet::new();
    for arrival in arrivals {
        if let Arrival::Change { from, to } = arrival {
            // Quelli modificati vanno in conflitto, ma git li scrive comunque.
            let Comparison { added, changed, .. } = compare(git, repository, from, to).await?;
            names.extend(added.into_iter().chain(changed));
        } else if let Some(commit) = arrival.commit() {
            names.extend(read_all(git, repository, &commit).await?);
        }
    }
    let nothing = BTreeSet::new();
    names.retain(|name| Removed(&nothing).leaves_no_room_for(repository.root(), name));
    without_tracked(git, repository, names).await
}

async fn in_the_way_of(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &str,
) -> Result<Vec<String>, GitError> {
    let Comparison {
        added,
        removed,
        submodules,
        ..
    } = compare(git, repository, "HEAD", commit).await?;
    let removed = Removed(&removed);
    let root = repository.root();
    let is_in_the_way = |name: &String| removed.leaves_no_room_for(root, name);
    let files = added.into_iter().filter(is_in_the_way);
    // Al posto di un submodule va bene una cartella, che può essere la sua. Un file verrebbe tolto.
    let is_file = |name: &String| {
        let found = RepositoryPath::parse(name.as_str()).map(|path| WorkFile::find(root, &path));
        matches!(found, Some(WorkFile::File { .. } | WorkFile::Link { .. }))
    };
    let submodules: BTreeSet<_> = submodules.into_iter().filter(is_file).collect();
    let submodules = without_tracked(git, repository, submodules).await?;
    Ok(files.chain(submodules).collect())
}

async fn in_the_way_of_merge(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<Vec<String>, GitError> {
    let to = commit.to_string();
    // Quasi sempre non c'è nulla: il commit in comune si cerca solo per saperne di più.
    if in_the_way_of(git, repository, &to).await?.is_empty() {
        return Ok(Vec::new());
    }
    let bases = read_merge_bases(git, repository, commit).await?;
    if bases.is_empty() {
        return in_the_way_of(git, repository, &to).await;
    }
    // Se i due branch si sono già uniti fra loro possono essere più di uno, e git tiene conto di tutti.
    let mut found = BTreeSet::new();
    for base in bases {
        found.extend(in_the_way_of_change(git, repository, &base.to_string(), &to).await?);
    }
    Ok(found.into_iter().collect())
}

async fn in_the_way_of_change(
    git: &Git,
    repository: &RepositoryLayout,
    from: &str,
    to: &str,
) -> Result<Vec<String>, GitError> {
    let mut found = in_the_way_of(git, repository, to).await?;
    if !found.is_empty() {
        let change = compare(git, repository, from, to).await?;
        let mut written = change.added.iter().chain(&change.changed);
        let written: BTreeSet<_> = written.by_ref().chain(&change.submodules).collect();
        found.retain(|name| written.contains(name));
    }
    Ok(found)
}

/// Un file registrato, tolto e poi ignorato nello stesso branch: riapplicando quei commit git lo
/// riscriverebbe con il vecchio contenuto, e subito dopo lo eliminerebbe.
async fn in_the_way_of_each(
    git: &Git,
    repository: &RepositoryLayout,
    names: BTreeSet<String>,
) -> Result<Vec<String>, GitError> {
    let is_present = |name: &String| {
        let path = RepositoryPath::parse(name.as_str());
        let found = path.map(|path| WorkFile::find(repository.root(), &path));
        matches!(found, Some(WorkFile::File { .. } | WorkFile::Link { .. }))
    };
    let present = names.into_iter().filter(is_present).collect();
    without_tracked(git, repository, present).await
}

/// Fra i nomi indicati, quelli che lo stage non conosce.
async fn without_tracked(
    git: &Git,
    repository: &RepositoryLayout,
    names: BTreeSet<String>,
) -> Result<Vec<String>, GitError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let tracked = git.reading(repository, "ls-files", ["-z"]).output().await?;
    let tracked = String::from_utf8_lossy(&tracked);
    let tracked: BTreeSet<_> = tracked.split_terminator('\0').map(folded).collect();
    let unknown = names.into_iter();
    let unknown = unknown.filter(|name| !tracked.contains(&folded(name)));
    Ok(unknown.collect())
}

/// File che se ne vanno insieme all'operazione, e lasciano libero il loro posto.
#[derive(Debug, Clone, Copy)]
struct Removed<'a>(&'a BTreeSet<String>);

impl Removed<'_> {
    /// Vero se al posto di `name` c'è qualcosa che resterebbe lì, e che andrebbe perso.
    fn leaves_no_room_for(self, work_tree: &Path, name: &str) -> bool {
        // Un nome che porta fuori dal repository git non lo scriverebbe comunque.
        let Some(path) = RepositoryPath::parse(name) else {
            return false;
        };
        match WorkFile::find(work_tree, &path) {
            WorkFile::Missing => false,
            // Dove il sistema non distingue le maiuscole può essere lo stesso file, che cambia nome.
            WorkFile::File { .. } | WorkFile::Link { .. } => {
                !self.0.iter().any(|known| folded(known) == folded(name))
            }
            WorkFile::Folder => self.is_outlived_by(&work_tree.join(name), name),
            WorkFile::Obstructed => {
                let mut parents = name.match_indices('/').map(|(end, _)| &name[..end]);
                !parents.any(|parent| self.0.contains(parent))
            }
        }
    }

    /// Vero se in una cartella resterebbe qualcosa, che impedirebbe di metterci un file.
    fn is_outlived_by(self, folder: &Path, name: &str) -> bool {
        let Ok(mut entries) = folder.read_dir() else {
            return true;
        };
        entries.any(|entry| {
            let Ok(entry) = entry else {
                return true;
            };
            let inside = format!("{name}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                self.is_outlived_by(&entry.path(), &inside)
            } else {
                !self.0.contains(&inside)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Removed;

    #[test]
    fn only_what_would_stay_is_in_the_way() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        for name in ["kept/file", "leaving/file", "mixed/file"] {
            std::fs::create_dir(root.join(name).parent().unwrap()).unwrap();
            std::fs::write(root.join(name), "").unwrap();
        }
        std::fs::write(root.join("mixed/secret"), "").unwrap();
        std::fs::write(root.join("known"), "").unwrap();
        std::fs::write(root.join("unknown"), "").unwrap();
        let leaving = ["leaving/file", "mixed/file", "known"].map(str::to_owned);
        let leaving = leaving.into();
        let removed = Removed(&leaving);
        let is_in_the_way = |name: &str| removed.leaves_no_room_for(root, name);

        for free in ["new", "new/file", "leaving", "known/file", "../outside"] {
            assert!(!is_in_the_way(free), "{free}");
        }
        for taken in ["unknown", "unknown/file", "kept", "mixed", "kept/file"] {
            assert!(is_in_the_way(taken), "{taken}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_name_that_only_changes_case_is_the_same_file() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Readme.md"), "").unwrap();
        let leaving = ["Readme.md".to_owned()].into();
        let removed = Removed(&leaving);
        assert!(!removed.leaves_no_room_for(folder.path(), "README.md"));
    }
}
