//! Perché un altro computer non ha risposto come ci si aspettava.

use crate::error::GitError;
use crate::runner::Answer;

/// Il server non è quello che dice di essere, o non lo si conosce ancora.
const NOT_TRUSTED: &[&str] = &[
    "Host key verification failed",
    "REMOTE HOST IDENTIFICATION HAS CHANGED",
    "SSL certificate problem",
    "certificate verification failed",
    "certificate verify failed",
    "SEC_E_UNTRUSTED_ROOT",
    "CERT_TRUST",
];

const NOT_RECOGNIZED: &[&str] = &[
    "Authentication failed",
    "could not read Username",
    "could not read Password",
    "unable to read askpass response",
    "returned error: 401",
    "returned error: 403",
    "Permission denied (",
    "Too many authentication failures",
];

const MISSING: &[&str] = &[
    "' not found",
    "returned error: 404",
    "returned error: 410",
    "does not appear to be a git repository",
];

const UNREACHABLE: &[&str] = &[
    "Could not resolve",
    "Connection refused",
    "Connection reset",
    "Connection timed out",
    "Failed to connect",
    "Network is unreachable",
    "No route to host",
    "RPC failed",
    "early EOF",
    "expected flush",
    "hung up unexpectedly",
    "unable to access",
    "unable to connect",
    "unexpected disconnect",
];

/// Fallimento di un comando in rete.
pub(crate) fn network_failure(answer: Answer, command: &str) -> GitError {
    // Ciò che scrive il server può dire qualsiasi cosa.
    let said: Vec<_> = answer.stderr.lines().collect();
    let said = said.iter().filter(|line| !line.starts_with("remote: "));
    let said = |reasons: &[&str]| {
        let mut lines = said.clone();
        lines.any(|line| reasons.iter().any(|reason| line.contains(reason)))
    };
    let (is_untrusted, is_unknown) = (said(NOT_TRUSTED), said(NOT_RECOGNIZED));
    let (is_missing, is_unreachable) = (said(MISSING), said(UNREACHABLE));
    let reason = answer.stderr.clone();
    if is_untrusted {
        GitError::ServerNotTrusted { reason }
    } else if is_unknown {
        GitError::AccessDenied { reason }
    } else if is_missing {
        GitError::RemoteNotFound { reason }
    } else if is_unreachable {
        GitError::Unreachable { reason }
    } else {
        answer.into_failure(command)
    }
}

#[cfg(test)]
mod tests {
    use talea_core::{ErrorCode, OperationError};

    use super::network_failure;
    use crate::runner::Answer;

    #[test]
    fn failures_are_told_apart() {
        for (stderr, code) in [
            (
                "fatal: unable to access 'https://a.b/c/': Could not resolve host: a.b",
                ErrorCode::RemoteUnreachable,
            ),
            (
                "error: RPC failed; curl 18 transfer closed\nfatal: early EOF",
                ErrorCode::RemoteUnreachable,
            ),
            (
                "ssh: connect to host a.b port 22: Connection timed out\nfatal: Could not read from remote repository.",
                ErrorCode::RemoteUnreachable,
            ),
            (
                "remote: Repository not found.\nfatal: repository 'https://a.b/c/' not found",
                ErrorCode::RemoteNotFound,
            ),
            (
                "fatal: '../c' does not appear to be a git repository\nfatal: Could not read from remote repository.",
                ErrorCode::RemoteNotFound,
            ),
            (
                "fatal: unable to access 'https://a.b/c/': The requested URL returned error: 403",
                ErrorCode::AccessDenied,
            ),
            (
                "git@a.b: Permission denied (publickey).\nfatal: Could not read from remote repository.",
                ErrorCode::AccessDenied,
            ),
            (
                "fatal: could not read Username for 'https://a.b': terminal prompts disabled",
                ErrorCode::AccessDenied,
            ),
            (
                "fatal: unable to access 'https://a.b/c/': SSL certificate problem: self-signed certificate",
                ErrorCode::ServerNotTrusted,
            ),
            (
                "Host key verification failed.\nfatal: Could not read from remote repository.",
                ErrorCode::ServerNotTrusted,
            ),
            (
                "remote: Authentication failed, or so says the server\nfatal: something else",
                ErrorCode::GitCommandFailed,
            ),
        ] {
            let answer = Answer {
                exit_code: Some(128),
                stdout: Vec::new(),
                stderr: stderr.to_owned(),
            };
            let error = OperationError::from(network_failure(answer, "fetch"));
            assert_eq!(error.code, code, "{stderr}");
        }
    }
}
