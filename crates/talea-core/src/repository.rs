//! Repository, commit e testa corrente.

use std::fmt;
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Identificatore di un repository aperto. Per le interfacce è un valore opaco.
///
/// Deriva dal percorso, quindi resta uguale dopo un riavvio del servizio.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct RepositoryId(String);

impl RepositoryId {
    pub fn from_root(root: &Path) -> Self {
        Self(root.to_string_lossy().replace('\\', "/"))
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
    pub fn new(layout: RepositoryLayout) -> Self {
        let root = layout.root();
        let name = root
            .file_name()
            .map_or_else(|| root.to_string_lossy(), |name| name.to_string_lossy())
            .into_owned();
        Self {
            id: RepositoryId::from_root(root),
            name,
            layout,
        }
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

    /// Cartella condivisa: due cartelle di lavoro collegate hanno lo stesso valore.
    pub fn common_dir(&self) -> &Path {
        match self {
            Self::Bare { git_dir } => git_dir,
            Self::WorkTree { common_dir, .. } => common_dir,
        }
    }
}

/// Identificatore completo di un commit: 40 cifre esadecimali con SHA-1, 64 con SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, JsonSchema)]
pub struct CommitId(String);

impl CommitId {
    /// Accetta solo un identificatore completo e scritto come lo scrive git.
    pub fn parse(value: &str) -> Option<Self> {
        let has_valid_length = matches!(value.len(), 40 | 64);
        let is_lowercase_hex = value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        (has_valid_length && is_lowercase_hex).then(|| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{CommitId, Repository, RepositoryLayout};

    fn work_tree(root: &str) -> RepositoryLayout {
        RepositoryLayout::WorkTree {
            work_tree: PathBuf::from(root),
            git_dir: PathBuf::from(root).join(".git"),
            common_dir: PathBuf::from(root).join(".git"),
        }
    }

    #[test]
    fn repository_is_named_after_its_folder() {
        assert_eq!(
            Repository::new(work_tree("/home/me/my project")).name,
            "my project"
        );
    }

    #[test]
    fn repository_id_does_not_depend_on_the_separator() {
        let forward = Repository::new(work_tree("D:/Projects/talea")).id;
        let backward = Repository::new(work_tree(r"D:\Projects\talea")).id;
        assert_eq!(forward, backward);
    }

    #[test]
    fn commit_id_accepts_only_full_lowercase_hashes() {
        assert!(CommitId::parse(&"a1".repeat(20)).is_some());
        assert!(CommitId::parse(&"0f".repeat(32)).is_some());
        for invalid in [
            "",
            "abc123",
            &"A1".repeat(20),
            &"g1".repeat(20),
            "(initial)",
        ] {
            assert!(
                CommitId::parse(invalid).is_none(),
                "{invalid} must be rejected"
            );
        }
    }
}
