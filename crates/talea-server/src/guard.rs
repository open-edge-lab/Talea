//! Difese che valgono per ogni richiesta, prima di qualunque altro controllo.
//!
//! Le stesse regole di Open2Bill:
//!
//! - **DNS rebinding**: un sito malevolo può far puntare il proprio dominio a 127.0.0.1 e parlare
//!   con il servizio come se fosse la stessa origine. L'host della richiesta resta però il suo
//!   dominio, quindi si accettano solo quelli di loopback.
//! - **Richieste da altri siti**: una pagina qualsiasi, o un'altra app su una porta diversa, può
//!   inviare richieste a `localhost`. Quelle alle API devono arrivare dalla stessa origine.

use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::middleware::Next;
use axum::response::Response;
use talea_core::{ErrorCode, OperationError};

use crate::response::ErrorResponse;
use crate::routes::ServiceState;

const LOOPBACK_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

pub async fn check_request(
    State(state): State<ServiceState>,
    request: Request,
    next: Next,
) -> Result<Response, ErrorResponse> {
    match inspect(request.uri(), request.headers()) {
        Ok(()) => Ok(next.run(request).await),
        Err(refusal) => {
            let request_id = state.app().next_request_id();
            tracing::warn!(%request_id, path = request.uri().path(), refusal.reason, "request refused");
            let error = OperationError::new(ErrorCode::RequestRejected, refusal.reason);
            Err(ErrorResponse::new(
                refusal.status,
                error.for_request(request_id),
            ))
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Refusal {
    status: StatusCode,
    reason: &'static str,
}

fn inspect(uri: &Uri, headers: &HeaderMap) -> Result<(), Refusal> {
    let host = request_host(uri, headers);
    let Some(host) = host.filter(|host| LOOPBACK_HOSTS.contains(&host_name(host))) else {
        return Err(Refusal {
            status: StatusCode::MISDIRECTED_REQUEST,
            reason: "the request was not addressed to this computer",
        });
    };
    if uri.path().starts_with("/api/") && !is_same_origin(headers, host) {
        return Err(Refusal {
            status: StatusCode::FORBIDDEN,
            reason: "the request comes from another site",
        });
    }
    Ok(())
}

/// Host a cui è rivolta la richiesta: con HTTP/2 sta nell'indirizzo, con HTTP/1 in `Host`.
fn request_host<'a>(uri: &'a Uri, headers: &'a HeaderMap) -> Option<&'a str> {
    match uri.authority() {
        Some(authority) => Some(authority.as_str()),
        None => headers.get(header::HOST)?.to_str().ok(),
    }
}

/// Toglie la porta: `localhost:7420` diventa `localhost`, `[::1]:7420` diventa `[::1]`.
fn host_name(host: &str) -> &str {
    match host.rfind(':') {
        Some(colon) if !host.ends_with(']') => &host[..colon],
        _ => host,
    }
}

/// Un'intestazione assente non è un rifiuto: i programmi che non sono browser non la inviano, e
/// contro di loro c'è il token.
fn is_same_origin(headers: &HeaderMap, host: &str) -> bool {
    let from_same_site = headers
        .get("sec-fetch-site")
        .is_none_or(|site| site == "same-origin" || site == "none");
    let from_same_host = headers.get(header::ORIGIN).is_none_or(|origin| {
        // Anche la porta conta: `localhost:3000` è un'altra app.
        origin
            .to_str()
            .ok()
            .and_then(|origin| origin.split_once("://"))
            .is_some_and(|(_, from)| from == host)
    });
    from_same_site && from_same_host
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Uri};

    use super::inspect;

    fn status(uri: &str, headers: &[(&'static str, &'static str)]) -> Option<StatusCode> {
        let headers: HeaderMap = headers
            .iter()
            .map(|(name, value)| {
                (
                    HeaderName::from_static(name),
                    HeaderValue::from_static(value),
                )
            })
            .collect();
        inspect(&uri.parse::<Uri>().unwrap(), &headers)
            .err()
            .map(|refusal| refusal.status)
    }

    #[test]
    fn only_loopback_hosts_are_served() {
        for host in [
            "localhost:7420",
            "127.0.0.1:7420",
            "[::1]:7420",
            "localhost",
            "[::1]",
        ] {
            assert_eq!(status("/", &[("host", host)]), None, "{host}");
        }
        for host in [
            "evil.test",
            "localhost.evil.test",
            "192.168.1.5:7420",
            "",
            "evil.test:localhost",
        ] {
            assert_eq!(
                status("/", &[("host", host)]),
                Some(StatusCode::MISDIRECTED_REQUEST),
                "{host}"
            );
        }
        assert_eq!(status("/", &[]), Some(StatusCode::MISDIRECTED_REQUEST));
    }

    #[test]
    fn http2_host_comes_from_the_address() {
        assert_eq!(status("https://localhost:7420/", &[]), None);
        assert_eq!(
            status("https://evil.test/", &[("host", "localhost")]),
            Some(StatusCode::MISDIRECTED_REQUEST)
        );
    }

    #[test]
    fn api_calls_from_other_origins_are_refused() {
        let host = ("host", "localhost:7420");
        assert_eq!(status("/api/session", &[host]), None);
        assert_eq!(
            status(
                "/api/session",
                &[host, ("origin", "https://localhost:7420")]
            ),
            None
        );
        assert_eq!(
            status("/api/session", &[host, ("sec-fetch-site", "same-origin")]),
            None
        );
        for other in [
            ("origin", "https://localhost:3000"),
            ("origin", "https://evil.test"),
            ("origin", "null"),
            ("sec-fetch-site", "cross-site"),
            ("sec-fetch-site", "same-site"),
        ] {
            assert_eq!(
                status("/api/session", &[host, other]),
                Some(StatusCode::FORBIDDEN),
                "{other:?}"
            );
        }
    }

    /// Un link verso Talea in un'altra pagina deve poter aprire l'interfaccia.
    #[test]
    fn pages_can_be_opened_from_other_sites() {
        assert_eq!(
            status(
                "/",
                &[("host", "localhost:7420"), ("sec-fetch-site", "cross-site")]
            ),
            None
        );
    }
}
