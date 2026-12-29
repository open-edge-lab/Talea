//! Fallimenti previsti quando si parla con un servizio.

use std::time::Duration;

use hyper::StatusCode;
use talea_core::{ErrorCode, OperationError};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum HostingError {
    #[error("{server} cannot be reached: {reason}")]
    Unreachable { server: String, reason: String },
    #[error("{server} did not answer within {} seconds", limit.as_secs())]
    TimedOut { server: String, limit: Duration },
    /// Il certificato non è valido: può esserci di mezzo qualcun altro.
    #[error("the identity of {server} is not known: {reason}")]
    ServerNotTrusted { server: String, reason: String },
    /// Non accetta più l'account: è scaduto, o l'utente gli ha tolto il permesso.
    #[error("{server} does not accept this account any more")]
    AccountNotAccepted { server: String },
    #[error("the account is not allowed to do this: {reason}")]
    NotAllowed { reason: String },
    /// Un'organizzazione di GitHub decide quali app possono vedere i suoi progetti.
    #[error("the organization has not approved Talea: {reason}")]
    OrganizationNotApproved { reason: String },
    /// Un servizio risponde così anche per ciò che non vuole far sapere.
    #[error("{what} does not exist, or the account cannot see it")]
    NotFound { what: String },
    #[error("too many requests in a short time")]
    TooManyRequests,
    /// Ha capito, ma non vuole farlo. Il motivo è scritto per l'utente.
    #[error("the service refused: {reason}")]
    Refused { status: StatusCode, reason: String },
    /// Da quando l'utente ha guardato una richiesta sono arrivati altri commit.
    #[error("the request has changed in the meantime: {reason}")]
    Changed { reason: String },
    /// Per una regola del progetto, un conflitto, o un controllo non riuscito.
    #[error("the request cannot be merged: {reason}")]
    NotMergeable { reason: String },
    #[error("unexpected answer from {server}: {reason}")]
    InvalidAnswer { server: String, reason: String },
}

impl From<HostingError> for OperationError {
    fn from(error: HostingError) -> Self {
        let code = match error {
            HostingError::Unreachable { .. } | HostingError::TimedOut { .. } => {
                ErrorCode::ServiceUnreachable
            }
            HostingError::ServerNotTrusted { .. } => ErrorCode::ServerNotTrusted,
            HostingError::AccountNotAccepted { .. } => ErrorCode::AccountNotAccepted,
            HostingError::NotAllowed { .. } => ErrorCode::AccountNotAllowed,
            HostingError::OrganizationNotApproved { .. } => ErrorCode::OrganizationNotApproved,
            HostingError::NotFound { .. } => ErrorCode::ProjectNotFound,
            HostingError::TooManyRequests => ErrorCode::TooManyRequests,
            HostingError::Refused { .. } => ErrorCode::ServiceRefused,
            HostingError::Changed { .. } => ErrorCode::ChangeRequestChanged,
            HostingError::NotMergeable { .. } => ErrorCode::ChangeRequestNotMergeable,
            HostingError::InvalidAnswer { .. } => ErrorCode::ServiceAnswerInvalid,
        };
        Self::new(code, error.to_string())
    }
}

/// Quanto si conserva di ciò che scrive un servizio per spiegarsi. Finisce nei log, e a ogni nuova domanda può ripetersi.
const LONGEST_REASON: usize = 2000;

/// Un motivo scritto da un servizio, accorciato se è troppo lungo.
pub(crate) fn brief(reason: &str) -> String {
    match reason.char_indices().nth(LONGEST_REASON) {
        Some((end, _)) => format!("{}…", &reason[..end]),
        None => reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{LONGEST_REASON, brief};

    #[test]
    fn a_long_reason_is_shortened() {
        assert_eq!(brief("perché no"), "perché no");
        let long = "è".repeat(LONGEST_REASON + 1);
        let expected = format!("{}…", "è".repeat(LONGEST_REASON));
        assert_eq!(brief(&long), expected);
        let exact = "è".repeat(LONGEST_REASON);
        assert_eq!(brief(&exact), exact);
    }
}
