//! Commit in un elenco.

use schemars::JsonSchema;
use serde::Serialize;

use crate::commit_id::CommitId;

/// Ciò che basta per riconoscere un commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CommitSummary {
    pub commit: CommitId,
    pub author: String,
    pub subject: String,
}

/// Commit che da una parte ci sono, e dall'altra mancano.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MissingCommits {
    /// I più recenti, se sono molti.
    pub commits: Vec<CommitSummary>,
    pub total: u64,
}
