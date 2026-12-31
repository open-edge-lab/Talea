//! Errori che attraversano il confine tra il motore e le interfacce.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Codice stabile di un errore, tradotto dall'interfaccia in un testo per l'utente.
///
/// I tipi TypeScript generati obbligano `ui/src/i18n` ad avere un testo per ogni codice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    GitNotFound,
    GitVersionUnsupported,
    GitCommandFailed,
    GitTimedOut,
    GitOutputInvalid,
    PathNotFound,
    RepositoryNotFound,
    RepositoryNotOpen,
    RepositoryNotTrusted,
    RepositoryOutsideAllowedRoots,
    RepositoryWithoutWorkTree,
    WorkTreeElsewhere,
    GitFolderExposed,
    RepositoryNotWatchable,
    RepositoryBusy,
    FilesChanged,
    FileNotWritable,
    FileObstructed,
    LinesNotSelectable,
    ProgramsNotTrusted,
    ProgramsChanged,
    SettingsWouldChange,
    ChangeInterrupted,
    IdentityUnknown,
    SigningFailed,
    NameTaken,
    NameNotAllowed,
    BranchInUse,
    FilesInTheWay,
    HiddenChangesInTheWay,
    LocalChangesStashed,
    LocalChangesTrashed,
    FolderNotEmpty,
    WorkTreeHasChanges,
    OperationPaused,
    NothingPaused,
    ConflictsLeft,
    ConflictMarkersLeft,
    CharacterNotAllowed,
    MergeNotStarted,
    OperationHalfAbandoned,
    CannotFastForward,
    NoCommits,
    EditorUnknown,
    EditorNotStarted,
    NothingToUndo,
    NothingToStash,
    UndoNotPossible,
    UndoBlocked,
    NotOnBranch,
    NoUpstream,
    RemoteBranchMissing,
    BranchesConfused,
    RemoteUnknown,
    RemoteUnreachable,
    RemoteNotFound,
    AccessDenied,
    ServerNotTrusted,
    RemoteBranchesElsewhere,
    RemotesOverlap,
    ServiceUnreachable,
    ServiceAnswerInvalid,
    ServiceRefused,
    SignInNotAvailable,
    AccountNotConnected,
    AccountNotAccepted,
    AccountNotAllowed,
    KeychainUnavailable,
    OrganizationNotApproved,
    ProjectNotFound,
    ChangeRequestChanged,
    ChangeRequestNotMergeable,
    TooManyRequests,
    BrowserNotOpened,
    SettingsNotSaved,
    OperationUnknown,
    OperationInputInvalid,
    SessionRequired,
    LoginCodeInvalid,
    RequestRejected,
    Internal,
}

/// Fallimento di un'operazione, così come nasce nel motore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationError {
    pub code: ErrorCode,
    /// Descrizione tecnica in inglese per log e dettagli, mai il testo mostrato all'utente.
    pub detail: String,
}

impl OperationError {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    /// Completa l'errore con la richiesta che l'ha prodotto, prima di consegnarlo a un'interfaccia.
    pub fn for_request(self, request_id: RequestId) -> AppError {
        AppError {
            code: self.code,
            detail: self.detail,
            request_id,
        }
    }
}

impl fmt::Display for OperationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.code, self.detail)
    }
}

impl std::error::Error for OperationError {}

/// Identifica una richiesta nei log e nei messaggi mostrati all'utente.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct RequestId(String);

impl RequestId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Errore consegnato a un'interfaccia: sempre riconducibile a una richiesta nei log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: ErrorCode,
    pub detail: String,
    pub request_id: RequestId,
}

#[cfg(test)]
mod tests {
    use super::{ErrorCode, OperationError, RequestId};

    #[test]
    fn app_error_is_serialized_with_a_stable_shape() {
        let error = OperationError::new(ErrorCode::RepositoryNotFound, "no repository here")
            .for_request(RequestId::new("a1-2"));

        let json = serde_json::to_value(&error).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "code": "repository_not_found",
                "detail": "no repository here",
                "requestId": "a1-2",
            })
        );
    }
}
