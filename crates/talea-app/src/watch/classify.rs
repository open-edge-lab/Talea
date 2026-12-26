//! Che cosa significa la modifica di un certo file.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;

use super::RepositoryChange;

/// Cartelle con i dati di git. In un worktree collegato sono due.
#[derive(Debug)]
pub struct GitFolders {
    own: PathBuf,
    common: PathBuf,
}

const NOTHING: RepositoryChange = RepositoryChange {
    references: false,
    files: false,
};
const REFERENCES: RepositoryChange = RepositoryChange {
    references: true,
    files: false,
};
const FILES: RepositoryChange = RepositoryChange {
    references: false,
    files: true,
};

impl GitFolders {
    pub fn of(layout: &RepositoryLayout) -> Self {
        let (own, common) = match layout {
            RepositoryLayout::Bare { git_dir } => (git_dir, git_dir),
            RepositoryLayout::WorkTree {
                git_dir,
                common_dir,
                ..
            } => (git_dir, common_dir),
        };
        Self {
            own: own.clone(),
            common: common.clone(),
        }
    }

    pub fn classify(&self, path: &Path) -> RepositoryChange {
        let inside = [&self.own, &self.common]
            .into_iter()
            .find_map(|folder| path.strip_prefix(folder).ok());
        match inside {
            Some(git_file) => classify_git_file(git_file),
            None => FILES,
        }
    }
}

/// Conta solo ciò che cambia quello che si vede. Tutto il resto, per esempio gli oggetti, i log e i
/// file temporanei con cui git prenota una scrittura, si ignora.
fn classify_git_file(path: &Path) -> RepositoryChange {
    if path.extension() == Some(OsStr::new("lock")) {
        return NOTHING;
    }
    let first = path.iter().next().and_then(OsStr::to_str);
    match first {
        Some("HEAD" | "config" | "config.worktree") => RepositoryChange::EVERYTHING,
        Some("refs" | "packed-refs" | "reftable" | "worktrees") => REFERENCES,
        // Togliere uno stash che non è l'ultimo riscrive solo il suo log.
        Some("logs") if path.starts_with("logs/refs/stash") => REFERENCES,
        // Gli ultimi compaiono e spariscono con un merge, un rebase o simili.
        Some(
            "index" | "info" | "MERGE_HEAD" | "CHERRY_PICK_HEAD" | "REVERT_HEAD" | "rebase-merge"
            | "rebase-apply" | "sequencer",
        ) => FILES,
        _ => NOTHING,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use talea_core::RepositoryLayout;

    use super::{FILES, GitFolders, NOTHING, REFERENCES};
    use crate::watch::RepositoryChange;

    #[test]
    fn only_what_can_be_seen_counts() {
        let work_tree = PathBuf::from("/work/talea");
        let folders = GitFolders::of(&RepositoryLayout::WorkTree {
            git_dir: work_tree.join(".git"),
            common_dir: work_tree.join(".git"),
            work_tree,
        });
        for (path, expected) in [
            ("src/main.rs", FILES),
            ("vendor/other/.git/HEAD", FILES),
            (".git/index", FILES),
            (".git/MERGE_HEAD", FILES),
            (".git/rebase-merge/msgnum", FILES),
            (".git/HEAD", RepositoryChange::EVERYTHING),
            (".git/refs/heads/feature/one", REFERENCES),
            (".git/packed-refs", REFERENCES),
            (".git/logs/refs/stash", REFERENCES),
            (".git/worktrees/other/HEAD", REFERENCES),
            (".git", NOTHING),
            (".git/index.lock", NOTHING),
            (".git/refs/heads/main.lock", NOTHING),
            (".git/objects/ab/cdef", NOTHING),
            (".git/logs/HEAD", NOTHING),
            (".git/COMMIT_EDITMSG", NOTHING),
        ] {
            let path = Path::new("/work/talea").join(path);
            assert_eq!(folders.classify(&path), expected, "{}", path.display());
        }
    }

    #[test]
    fn linked_work_tree_has_its_own_index_and_shared_branches() {
        let common = PathBuf::from("/work/main/.git");
        let folders = GitFolders::of(&RepositoryLayout::WorkTree {
            work_tree: PathBuf::from("/work/linked"),
            git_dir: common.join("worktrees/linked"),
            common_dir: common.clone(),
        });
        assert_eq!(
            folders.classify(&common.join("worktrees/linked/index")),
            FILES
        );
        assert_eq!(
            folders.classify(&common.join("refs/heads/main")),
            REFERENCES
        );
        assert_eq!(folders.classify(Path::new("/work/linked/a.txt")), FILES);
    }
}
