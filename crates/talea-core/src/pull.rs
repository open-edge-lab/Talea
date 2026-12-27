//! Ricevere ciò che hanno inviato gli altri.

use schemars::JsonSchema;
use serde::Serialize;

use crate::commit_id::CommitId;

/// Come unire ciò che si riceve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullWay {
    /// Se si è andati avanti entrambi nasce un commit di unione.
    Merge,
    /// I propri commit vengono riapplicati dopo quelli ricevuti.
    Rebase,
    /// Solo se al branch basta avanzare.
    FastForward,
}

/// Commit che si era già ricevuto, e che nel remoto non c'è più.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct WithdrawnCommit {
    pub commit: CommitId,
    pub author: String,
    pub subject: String,
}
