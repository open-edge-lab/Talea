//! Perché non si è riusciti a parlare con un server.

use std::error::Error;
use std::io;

use crate::error::HostingError;

pub fn of_connection(server: &str, error: &(dyn Error + 'static)) -> HostingError {
    let server = server.to_owned();
    if let Some(rustls::Error::InvalidCertificate(reason)) = find::<rustls::Error>(error) {
        let reason = reason.to_string();
        return HostingError::ServerNotTrusted { server, reason };
    }
    let reason = reasons(error).join(": ");
    HostingError::Unreachable { server, reason }
}

/// Un errore di sistema può contenerne un altro, che non compare fra le sue cause.
fn next<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a (dyn Error + 'static)> {
    let inner = error
        .downcast_ref::<io::Error>()
        .and_then(io::Error::get_ref);
    match inner {
        Some(inner) => Some(inner),
        None => error.source(),
    }
}

fn find<'a, T: Error + 'static>(error: &'a (dyn Error + 'static)) -> Option<&'a T> {
    std::iter::successors(Some(error), |error| next(*error)).find_map(|error| error.downcast_ref())
}

/// Dalla più generale alla più precisa, senza ripetizioni.
fn reasons(error: &(dyn Error + 'static)) -> Vec<String> {
    let mut reasons: Vec<String> = Vec::new();
    for error in std::iter::successors(Some(error), |error| next(*error)) {
        let reason = error.to_string();
        if reasons.last().is_none_or(|last| !last.contains(&reason)) {
            reasons.push(reason);
        }
    }
    reasons
}
