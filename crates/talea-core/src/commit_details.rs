//! Un commit raccontato per intero.

use schemars::JsonSchema;
use serde::Serialize;

use crate::commit_id::CommitId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CommitDetails {
    pub id: CommitId,
    pub parents: Vec<CommitId>,
    pub subject: String,
    /// Testo dopo la prima riga. Spesso è vuoto.
    pub body: String,
    pub author: Signature,
    /// Chi lo ha registrato: di solito l'autore, un altro dopo un rebase o un merge dal sito.
    pub committer: Signature,
}

/// Chi e quando.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Signature {
    pub name: String,
    pub email: String,
    /// Secondi dal 1970.
    pub at: i64,
}

/// Righe cambiate in un file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LineCount {
    pub path: String,
    /// Assente per i file binari, in cui non esistono righe.
    pub lines: Option<ChangedLines>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ChangedLines {
    pub added: usize,
    pub removed: usize,
}
