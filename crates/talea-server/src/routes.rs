//! Indirizzi del servizio.

mod watch;

use std::sync::Arc;
use std::time::{Instant, SystemTime};

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderMap, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{any, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use talea_app::App;
use talea_core::{ErrorCode, OperationError};

use crate::login_codes::LoginCodes;
use crate::response::{ErrorResponse, add_security_headers};
use crate::sessions::Sessions;
use crate::{assets, guard};

/// Quanto può essere grande la richiesta di chi ha già fatto l'accesso. Mettere in stage tutto vuol dire
/// indicare ogni file: una cartella non ignorata per errore ne contiene anche centinaia di migliaia.
const MAX_OPERATION_INPUT: usize = 64 * 1024 * 1024;

/// Ciò che serve a rispondere alle richieste. Le copie condividono gli stessi dati.
#[derive(Debug, Clone)]
pub struct ServiceState(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    app: App,
    sessions: Sessions,
    login_codes: LoginCodes,
}

impl ServiceState {
    pub fn new(app: App, login_codes: LoginCodes) -> Self {
        Self(Arc::new(Inner {
            app,
            sessions: Sessions::default(),
            login_codes,
        }))
    }

    pub fn app(&self) -> &App {
        &self.0.app
    }

    fn sessions(&self) -> &Sessions {
        &self.0.sessions
    }

    fn refuse(&self, code: ErrorCode, detail: impl Into<String>) -> ErrorResponse {
        OperationError::new(code, detail)
            .for_request(self.app().next_request_id())
            .into()
    }
}

pub fn router(state: ServiceState) -> Router {
    // Tutto ciò che sta sotto `/api` richiede un accesso, compresi gli indirizzi inesistenti.
    // L'unica eccezione è dichiarata qui: la richiesta con cui l'accesso si ottiene.
    let signed_in = Router::new()
        .route(
            "/api/operations/{name}",
            post(call_operation).layer(DefaultBodyLimit::max(MAX_OPERATION_INPUT)),
        )
        .route("/api/watch", post(watch::watch_repository))
        .route("/api/{*unknown}", any(unknown_address))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_session,
        ));
    Router::new()
        .route("/api/session", post(start_session))
        .merge(signed_in)
        .fallback(assets::serve_file)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            guard::check_request,
        ))
        .layer(middleware::from_fn(add_security_headers))
        .with_state(state)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionRequest {
    code: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionGrant {
    session_token: String,
}

async fn start_session(
    State(state): State<ServiceState>,
    body: Result<Json<SessionRequest>, JsonRejection>,
) -> Result<Json<SessionGrant>, ErrorResponse> {
    let Json(SessionRequest { code }) =
        body.map_err(|error| state.refuse(ErrorCode::OperationInputInvalid, error.body_text()))?;
    let is_valid = state
        .0
        .login_codes
        .redeem(&code, SystemTime::now())
        .map_err(|error| state.refuse(ErrorCode::Internal, error.to_string()))?;
    if !is_valid {
        return Err(state.refuse(
            ErrorCode::LoginCodeInvalid,
            "the code is unknown or expired",
        ));
    }
    let token = state
        .0
        .sessions
        .start(Instant::now())
        .map_err(|error| state.refuse(ErrorCode::Internal, error.to_string()))?;
    tracing::info!("session started");
    Ok(Json(SessionGrant {
        session_token: token.reveal().to_owned(),
    }))
}

async fn call_operation(
    State(state): State<ServiceState>,
    Path(name): Path<String>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<Value>, ErrorResponse> {
    let Json(input) =
        body.map_err(|error| state.refuse(ErrorCode::OperationInputInvalid, error.body_text()))?;
    Ok(Json(state.app().call(&name, input).await?))
}

async fn unknown_address(State(state): State<ServiceState>) -> ErrorResponse {
    state.refuse(
        ErrorCode::OperationUnknown,
        "there is nothing at this address",
    )
}

async fn require_session(
    State(state): State<ServiceState>,
    mut request: Request,
    next: Next,
) -> Result<Response, ErrorResponse> {
    let session = bearer_token(request.headers())
        .and_then(|token| state.sessions().accept(token, Instant::now()));
    let Some(session) = session else {
        return Err(state.refuse(
            ErrorCode::SessionRequired,
            "a valid session token is required",
        ));
    };
    // Chi risponde a lungo deve poter controllare che l'accesso valga ancora.
    request.extensions_mut().insert(session);
    Ok(next.run(request).await)
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

#[cfg(test)]
mod tests;
