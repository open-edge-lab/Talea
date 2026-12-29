//! Repository, commit e testa corrente.

use std::fmt;
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commit_id::CommitId;

/// Identificatore di un repository aperto. Per le interfacce è un valore opaco.
///
/// Deriva dal percorso, quindi resta uguale dopo un riavvio del servizio.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct RepositoryId(String);

impl RepositoryId {
    /// `None` se il percorso non è un testo valido: sostituirne i caratteri potrebbe dare lo
    /// stesso identificatore a due repository diversi.
    fn from_root(root: &Path) -> Option<Self> {
        let root = root.to_str()?;
        // Altrove `\` è un carattere ammesso nei nomi, non un separatore.
        Some(Self(if cfg!(windows) {
            root.replace('\\', "/")
        } else {
            root.to_owned()
        }))
    }
}

impl fmt::Display for RepositoryId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Repository riconosciuto sul disco.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    pub id: RepositoryId,
    pub name: String,
    pub layout: RepositoryLayout,
}

impl Repository {
    /// `None` se il percorso della cartella non è un testo valido.
    pub fn new(layout: RepositoryLayout) -> Option<Self> {
        let root = layout.root();
        let id = RepositoryId::from_root(root)?;
        let name = root
            .file_name()
            .unwrap_or(root.as_os_str())
            .to_str()?
            .to_owned();
        Some(Self { id, name, layout })
    }
}

/// Dove stanno i file di lavoro e i dati di git.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RepositoryLayout {
    /// Solo dati di git, senza file di lavoro.
    Bare { git_dir: PathBuf },
    /// Cartella di lavoro, principale o collegata con `git worktree`.
    WorkTree {
        work_tree: PathBuf,
        git_dir: PathBuf,
        /// Dati condivisi fra tutte le cartelle di lavoro dello stesso repository.
        common_dir: PathBuf,
    },
}

impl RepositoryLayout {
    /// Cartella che identifica il repository per l'utente.
    pub fn root(&self) -> &Path {
        match self {
            Self::Bare { git_dir } => git_dir,
            Self::WorkTree { work_tree, .. } => work_tree,
        }
    }

    /// Cartella con i file di lavoro. Un repository `bare` non ne ha.
    pub fn work_tree(&self) -> Option<&Path> {
        match self {
            Self::Bare { .. } => None,
            Self::WorkTree { work_tree, .. } => Some(work_tree),
        }
    }

    /// Cartella con lo stage e le operazioni in corso di questa cartella di lavoro.
    pub fn git_dir(&self) -> &Path {
        match self {
            Self::Bare { git_dir } | Self::WorkTree { git_dir, .. } => git_dir,
        }
    }

    /// Cartella condivisa: due cartelle di lavoro collegate hanno lo stesso valore.
    pub fn common_dir(&self) -> &Path {
        match self {
            Self::Bare { git_dir } => git_dir,
            Self::WorkTree { common_dir, .. } => common_dir,
        }
    }
}

/// Punto in cui si trova la cartella di lavoro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Head {
    /// Su un branch con almeno un commit.
    Branch { name: String, commit: CommitId },
    /// Su un commit, senza branch.
    Detached { commit: CommitId },
    /// Su un branch che non ha ancora commit.
    Unborn { name: String },
}

impl Head {
    pub fn commit(&self) -> Option<CommitId> {
        match self {
            Self::Branch { commit, .. } | Self::Detached { commit } => Some(*commit),
            Self::Unborn { .. } => None,
        }
    }

    /// Nome del branch corrente, anche se non ha ancora commit.
    pub fn branch(&self) -> Option<&str> {
        match self {
            Self::Branch { name, .. } | Self::Unborn { name } => Some(name),
            Self::Detached { .. } => None,
        }
    }

    /// La stessa testa, su un altro commit.
    #[must_use]
    pub fn moved_to(&self, commit: CommitId) -> Self {
        match self {
            Self::Branch { name, .. } | Self::Unborn { name } => Self::Branch {
                name: name.clone(),
                commit,
            },
            Self::Detached { .. } => Self::Detached { commit },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Repository, RepositoryLayout};

    fn work_tree(root: &str) -> RepositoryLayout {
        RepositoryLayout::WorkTree {
            work_tree: PathBuf::from(root),
            git_dir: PathBuf::from(root).join(".git"),
            common_dir: PathBuf::from(root).join(".git"),
        }
    }

    #[test]
    fn repository_is_named_after_its_folder() {
        let repository = Repository::new(work_tree("/home/me/my project")).unwrap();
        assert_eq!(repository.name, "my project");
    }

    #[cfg(windows)]
    #[test]
    fn separators_do_not_matter_on_windows() {
        let forward = Repository::new(work_tree("D:/Projects/talea")).unwrap();
        let backward = Repository::new(work_tree(r"D:\Projects\talea")).unwrap();
        assert_eq!(forward.id, backward.id);
    }

    #[cfg(unix)]
    #[test]
    fn different_folders_never_share_an_id() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let nested = Repository::new(work_tree("/work/a/b")).unwrap();
        let backslash = Repository::new(work_tree(r"/work/a\b")).unwrap();
        assert_ne!(nested.id, backslash.id);

        let unreadable = PathBuf::from(OsStr::from_bytes(b"/work/\xff"));
        assert_eq!(
            Repository::new(RepositoryLayout::Bare {
                git_dir: unreadable
            }),
            None
        );
    }
}
