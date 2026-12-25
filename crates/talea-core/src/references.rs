//! Branch, tag, modifiche messe da parte e cartelle di lavoro collegate.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Serialize;

use crate::commit_id::CommitId;
use crate::repository::Head;

/// Tutto ciò che in un repository dà un nome a un commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct References {
    pub head: Head,
    pub branches: Vec<LocalBranch>,
    pub remote_branches: Vec<RemoteBranch>,
    pub tags: Vec<Tag>,
    /// Dalla più recente.
    pub stashes: Vec<Stash>,
    /// Tutte le cartelle di lavoro, compresa quella aperta. Vuoto se è l'unica.
    pub work_trees: Vec<LinkedWorkTree>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LocalBranch {
    pub name: String,
    pub commit: CommitId,
    /// Branch seguito, per esempio `origin/main`. Può non esistere più.
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RemoteBranch {
    pub remote: String,
    /// Nome senza quello del remoto.
    pub name: String,
    pub commit: CommitId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Tag {
    pub name: String,
    pub commit: CommitId,
}

/// Modifiche messe da parte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Stash {
    pub commit: CommitId,
    /// Commit su cui si lavorava in quel momento.
    pub base: CommitId,
    pub message: String,
    /// Secondi dal 1970.
    pub created_at: i64,
}

/// Cartella di lavoro dello stesso repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LinkedWorkTree {
    pub path: PathBuf,
    /// Branch su cui si trova. Assente se è su un commit senza branch.
    pub branch: Option<String>,
    pub commit: Option<CommitId>,
    pub is_current: bool,
}
