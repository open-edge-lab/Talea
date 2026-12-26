//! File di lavoro che un comando sovrascriverebbe senza avvisare.
//!
//! Git protegge i file nuovi, ma per `merge`, `rebase`, `cherry-pick`, `revert` e `reset` quelli ignorati
//! non contano: una configurazione con delle password, un tempo registrata e ora ignorata, verrebbe
//! sostituita in silenzio.

use std::collections::BTreeSet;
use std::path::Path;

use talea_core::{CommitId, RepositoryLayout, RepositoryPath};

use crate::commit::COMPARE;
use crate::comparison::{Comparison, compare};
use crate::error::GitError;
use crate::merge::read_merge_base;
use crate::runner::Git;
use crate::work_file::WorkFile;

/// File che un comando porterà nella cartella di lavoro. I commit si possono indicare anche con il nome
/// completo di un riferimento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrival {
    /// Tutti quelli di un commit.
    Whole { commit: String },
    /// Quelli che un altro branch ha cambiato da quando si è separato da quello corrente.
    Merge { commit: CommitId },
    /// Solo quelli cambiati fra due commit.
    Change { from: String, to: String },
    /// Quelli cambiati, uno alla volta, dai commit del branch corrente che si riapplicano su un altro.
    Replay { onto: String },
}

impl Arrival {
    /// Commit da cui arrivano, se è uno solo.
    pub fn commit(&self) -> Option<String> {
        match self {
            Self::Whole { commit } | Self::Change { to: commit, .. } => Some(commit.clone()),
            Self::Merge { commit } => Some(commit.to_string()),
            Self::Replay { .. } => None,
        }
    }
}

/// Nomi dei file che verrebbero sovrascritti, e che l'ultimo commit non contiene.
pub async fn find_overwritten(
    git: &Git,
    repository: &RepositoryLayout,
    arrivals: &[Arrival],
) -> Result<Vec<String>, GitError> {
    let mut found = BTreeSet::new();
    for arrival in arrivals {
        found.extend(match arrival {
            Arrival::Whole { commit } => in_the_way_of(git, repository, commit).await?,
            Arrival::Merge { commit } => in_the_way_of_merge(git, repository, *commit).await?,
            Arrival::Change { from, to } => in_the_way_of_change(git, repository, from, to).await?,
            Arrival::Replay { onto } => in_the_way_of_replay(git, repository, onto).await?,
        });
    }
    Ok(found.into_iter().collect())
}

async fn in_the_way_of(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &str,
) -> Result<Vec<String>, GitError> {
    let Comparison { added, removed, .. } = compare(git, repository, "HEAD", commit).await?;
    let removed = Removed(&removed);
    let is_in_the_way = |name: &String| removed.leaves_no_room_for(repository.root(), name);
    Ok(added.into_iter().filter(is_in_the_way).collect())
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
    match read_merge_base(git, repository, commit).await? {
        Some(base) => in_the_way_of_change(git, repository, &base.to_string(), &to).await,
        None => in_the_way_of(git, repository, &to).await,
    }
}

async fn in_the_way_of_change(
    git: &Git,
    repository: &RepositoryLayout,
    from: &str,
    to: &str,
) -> Result<Vec<String>, GitError> {
    let mut found = in_the_way_of(git, repository, to).await?;
    if !found.is_empty() {
        let Comparison { added, changed, .. } = compare(git, repository, from, to).await?;
        found.retain(|name| added.contains(name) || changed.contains(name));
    }
    Ok(found)
}

/// Un file registrato, tolto e poi ignorato nello stesso branch: riapplicando quei commit git lo
/// riscriverebbe con il vecchio contenuto, e subito dopo lo eliminerebbe.
async fn in_the_way_of_replay(
    git: &Git,
    repository: &RepositoryLayout,
    onto: &str,
) -> Result<Vec<String>, GitError> {
    let range = format!("{onto}..HEAD");
    let arguments = ["--no-merges", &range, "--"];
    let reading = git.reading(repository, "rev-list", arguments);
    let commits = reading.output().await?;
    if commits.is_empty() {
        return Ok(Vec::new());
    }
    let options = [
        "--stdin",
        "-r",
        "--root",
        "--no-commit-id",
        "--name-only",
        "--no-renames",
        "--diff-filter=AMT",
        "-z",
    ];
    let reading = git.reading(repository, COMPARE, options).about(commits);
    let output = reading.output().await?;
    let output = String::from_utf8_lossy(&output);
    let names: BTreeSet<_> = output.split_terminator('\0').collect();
    let is_present = |name: &&str| {
        let path = RepositoryPath::parse(*name);
        let found = path.map(|path| WorkFile::find(repository.root(), &path));
        matches!(found, Some(WorkFile::File { .. } | WorkFile::Link { .. }))
    };
    let mut present: Vec<_> = names.into_iter().filter(is_present).collect();
    if present.is_empty() {
        return Ok(Vec::new());
    }
    let tracked = git.reading(repository, "ls-files", ["-z"]).output().await?;
    let tracked = String::from_utf8_lossy(&tracked);
    let tracked: BTreeSet<_> = tracked.split_terminator('\0').map(folded).collect();
    present.retain(|name| !tracked.contains(&folded(name)));
    Ok(present.into_iter().map(str::to_owned).collect())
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

/// Nome com'è per il sistema: su Windows e macOS di solito `README` e `readme` sono lo stesso file.
fn folded(name: &str) -> String {
    if cfg!(any(windows, target_os = "macos")) {
        name.to_lowercase()
    } else {
        name.to_owned()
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
