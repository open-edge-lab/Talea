//! Inviare il proprio lavoro agli altri.

use schemars::JsonSchema;
use serde::Serialize;

use crate::commit_id::CommitId;
use crate::commit_summary::MissingCommits;
use crate::reference_name::ReferenceName;

/// Branch in un remoto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RemotePlace {
    pub remote: String,
    /// Nome senza quello del remoto.
    pub name: ReferenceName,
}

/// Che cosa c'è nel remoto, e manca nel branch che andrebbe al suo posto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RemoteDifference {
    /// Branch locale.
    pub branch: String,
    pub to: RemotePlace,
    /// Dove si trova il branch remoto.
    pub commit: CommitId,
    pub missing: MissingCommits,
    /// Vero se sono le versioni di prima di commit dell'utente, che qui li ha riscritti: unendoli tornerebbero doppi.
    pub is_own_rewrite: bool,
}
