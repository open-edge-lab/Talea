//! `/api/watch`: novità di un repository, una riga JSON per ognuna, finché il browser ascolta.

use std::convert::Infallible;
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use futures_util::stream;
use serde::Deserialize;
use talea_app::RepositoryWatch;
use talea_core::{ErrorCode, RepositoryId};

use super::ServiceState;
use crate::response::ErrorResponse;
use crate::secret::Fingerprint;

/// Ogni quanto inviare una riga vuota se non succede nulla: così il servizio si accorge se il
/// browser non c'è più.
const HEARTBEAT: Duration = Duration::from_secs(20);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WatchRequest {
    repository: RepositoryId,
}

pub async fn watch_repository(
    State(state): State<ServiceState>,
    Extension(session): Extension<Fingerprint>,
    body: Result<Json<WatchRequest>, JsonRejection>,
) -> Result<Response, ErrorResponse> {
    let Json(WatchRequest { repository }) =
        body.map_err(|error| state.refuse(ErrorCode::OperationInputInvalid, error.body_text()))?;
    let watch = state.app().watch(&repository).await?;
    let listener = Listener {
        state,
        session,
        watch,
    };
    let lines = stream::unfold(listener, async |mut listener| {
        let line = listener.next_line().await?;
        Some((Ok::<_, Infallible>(line), listener))
    });
    let headers = [(header::CONTENT_TYPE, "application/x-ndjson")];
    Ok((headers, Body::from_stream(lines)).into_response())
}

/// Browser in ascolto. Quando smette, l'osservazione finisce con lui.
struct Listener {
    state: ServiceState,
    session: Fingerprint,
    watch: RepositoryWatch,
}

impl Listener {
    /// Prossima riga da inviare, o `None` per chiudere.
    async fn next_line(&mut self) -> Option<Bytes> {
        let change = tokio::time::timeout(HEARTBEAT, self.watch.changed()).await;
        // L'accesso può essere scaduto mentre la pagina restava aperta.
        if !self
            .state
            .sessions()
            .is_active(&self.session, Instant::now())
        {
            return None;
        }
        let mut line = match change {
            Ok(change) => serde_json::to_vec(&change?).ok()?,
            Err(_nothing_happened) => Vec::new(),
        };
        line.push(b'\n');
        Some(line.into())
    }
}
