//! Risposte di errore e intestazioni di sicurezza.

use axum::Json;
use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use talea_core::{AppError, ErrorCode};

/// Errore in JSON, con lo stato HTTP che gli corrisponde.
#[derive(Debug)]
pub struct ErrorResponse {
    status: StatusCode,
    error: AppError,
}

impl ErrorResponse {
    pub fn new(status: StatusCode, error: AppError) -> Self {
        Self { status, error }
    }
}

impl From<AppError> for ErrorResponse {
    fn from(error: AppError) -> Self {
        Self {
            status: status_of(error.code),
            error,
        }
    }
}

impl IntoResponse for ErrorResponse {
    fn into_response(self) -> Response {
        (self.status, Json(self.error)).into_response()
    }
}

fn status_of(code: ErrorCode) -> StatusCode {
    match code {
        ErrorCode::OperationInputInvalid => StatusCode::BAD_REQUEST,
        ErrorCode::SessionRequired | ErrorCode::LoginCodeInvalid => StatusCode::UNAUTHORIZED,
        ErrorCode::RequestRejected | ErrorCode::RepositoryOutsideAllowedRoots => {
            StatusCode::FORBIDDEN
        }
        ErrorCode::OperationUnknown
        | ErrorCode::PathNotFound
        | ErrorCode::RemoteUnknown
        | ErrorCode::RepositoryNotFound
        | ErrorCode::RepositoryNotOpen => StatusCode::NOT_FOUND,
        ErrorCode::ProgramsNotTrusted
        | ErrorCode::ProgramsChanged
        | ErrorCode::SettingsWouldChange
        | ErrorCode::ChangeInterrupted
        | ErrorCode::FilesChanged
        | ErrorCode::FileNotWritable
        | ErrorCode::FileObstructed
        | ErrorCode::LinesNotSelectable
        | ErrorCode::IdentityUnknown
        | ErrorCode::SigningFailed
        | ErrorCode::NameTaken
        | ErrorCode::NameNotAllowed
        | ErrorCode::BranchesConfused
        | ErrorCode::BranchInUse
        | ErrorCode::FilesInTheWay
        | ErrorCode::HiddenChangesInTheWay
        | ErrorCode::LocalChangesStashed
        | ErrorCode::LocalChangesTrashed
        | ErrorCode::FolderNotEmpty
        | ErrorCode::WorkTreeHasChanges
        | ErrorCode::OperationPaused
        | ErrorCode::EditorUnknown
        | ErrorCode::EditorNotStarted
        | ErrorCode::NothingPaused
        | ErrorCode::ConflictsLeft
        | ErrorCode::ConflictMarkersLeft
        | ErrorCode::CharacterNotAllowed
        | ErrorCode::MergeNotStarted
        | ErrorCode::OperationHalfAbandoned
        | ErrorCode::CannotFastForward
        | ErrorCode::NotOnBranch
        | ErrorCode::NoUpstream
        | ErrorCode::RemoteBranchMissing
        | ErrorCode::NoCommits
        | ErrorCode::UndoBlocked
        | ErrorCode::AccountNotConnected
        | ErrorCode::SignInNotAvailable
        | ErrorCode::NothingToUndo
        | ErrorCode::NothingToStash
        | ErrorCode::UndoNotPossible
        | ErrorCode::RepositoryBusy
        | ErrorCode::RepositoryNotTrusted
        | ErrorCode::RepositoryNotWatchable
        | ErrorCode::RepositoryWithoutWorkTree
        | ErrorCode::RemoteBranchesElsewhere
        | ErrorCode::RemotesOverlap
        | ErrorCode::WorkTreeElsewhere
        | ErrorCode::GitFolderExposed => StatusCode::CONFLICT,
        // Un accesso negato non è 401 né 403: lo nega un altro server, e quello a Talea vale ancora.
        ErrorCode::AccessDenied
        | ErrorCode::AccountNotAccepted
        | ErrorCode::KeychainUnavailable
        | ErrorCode::AccountNotAllowed
        | ErrorCode::GitCommandFailed
        | ErrorCode::GitOutputInvalid
        | ErrorCode::OrganizationNotApproved
        | ErrorCode::ProjectNotFound
        | ErrorCode::ChangeRequestChanged
        | ErrorCode::ChangeRequestNotMergeable
        | ErrorCode::RemoteNotFound
        | ErrorCode::RemoteUnreachable
        | ErrorCode::ServerNotTrusted
        | ErrorCode::ServiceAnswerInvalid
        | ErrorCode::ServiceRefused
        | ErrorCode::ServiceUnreachable
        | ErrorCode::TooManyRequests => StatusCode::BAD_GATEWAY,
        ErrorCode::GitNotFound | ErrorCode::GitVersionUnsupported => {
            StatusCode::SERVICE_UNAVAILABLE
        }
        ErrorCode::GitTimedOut => StatusCode::GATEWAY_TIMEOUT,
        ErrorCode::BrowserNotOpened | ErrorCode::SettingsNotSaved | ErrorCode::Internal => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// Solo contenuti del servizio stesso, nessun codice in linea, mai dentro un'altra pagina.
const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
     img-src 'self' data:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; \
     frame-ancestors 'none'";

/// Intestazioni comuni a tutte le risposte.
///
/// Manca di proposito `Strict-Transport-Security`: su `localhost` varrebbe per ogni porta e
/// bloccherebbe le altre app locali che usano HTTP.
const SECURITY_HEADERS: [(HeaderName, &str); 6] = [
    (header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::REFERRER_POLICY, "no-referrer"),
    (
        HeaderName::from_static("cross-origin-opener-policy"),
        "same-origin",
    ),
    (
        HeaderName::from_static("cross-origin-resource-policy"),
        "same-origin",
    ),
    (
        HeaderName::from_static("permissions-policy"),
        "camera=(), geolocation=(), microphone=()",
    ),
];

pub async fn add_security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in SECURITY_HEADERS {
        headers.insert(name, HeaderValue::from_static(value));
    }
    // I dati dei repository non devono restare nella cache del browser.
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    response
}
