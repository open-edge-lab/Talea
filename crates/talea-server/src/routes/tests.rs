use std::time::{Duration, SystemTime};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use axum::response::Response;
use futures_util::StreamExt;
use serde_json::{Value, json};
use talea_app::{App, AppParts, FolderAccess, Settings};
use talea_testkit::TestRepository;
use tempfile::TempDir;
use tower::ServiceExt;

use super::{ServiceState, router};
use crate::login_codes::LoginCodes;

/// Servizio completo, senza rete, con una cartella temporanea per i codici di accesso.
struct TestService {
    router: Router,
    codes: LoginCodes,
    _folder: TempDir,
}

impl TestService {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let codes = LoginCodes::in_folder(folder.path().to_owned());
        let app = App::new(AppParts::of_this_computer(
            FolderAccess::Everywhere,
            Settings::forgetful(),
        ));
        let router = router(ServiceState::new(app, codes.clone()));
        Self {
            router,
            codes,
            _folder: folder,
        }
    }

    fn new_code(&self) -> String {
        let link = self.codes.issue_link(7420, SystemTime::now()).unwrap();
        link.split_once("#code=").unwrap().1.to_owned()
    }

    async fn sign_in(&self) -> String {
        let (status, grant) = self
            .post("/api/session", None, json!({ "code": self.new_code() }))
            .await;
        assert_eq!(status, StatusCode::OK, "{grant}");
        grant["sessionToken"].as_str().unwrap().to_owned()
    }

    async fn post(&self, path: &str, token: Option<&str>, body: Value) -> (StatusCode, Value) {
        self.send(Self::request(path, token, &body)).await
    }

    fn request(path: &str, token: Option<&str>, body: &Value) -> Request<Body> {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header(header::HOST, "localhost:7420")
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(token) = token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        request.body(Body::from(body.to_string())).unwrap()
    }

    async fn answer(&self, request: Request<Body>) -> Response {
        self.router.clone().oneshot(request).await.unwrap()
    }

    async fn send(&self, request: Request<Body>) -> (StatusCode, Value) {
        let response = self.answer(request).await;
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }
}

#[tokio::test]
async fn signed_in_browser_can_open_a_repository() {
    let service = TestService::new();
    let token = service.sign_in().await;
    let test = TestRepository::with_commit();

    let (status, repository) = service
        .post(
            "/api/operations/repo.open",
            Some(&token),
            json!({ "path": test.work_tree() }),
        )
        .await;

    assert_eq!(status, StatusCode::OK, "{repository}");
    assert_eq!(repository["name"], "repository");
}

/// Mettere in stage tutto indica i file uno per uno.
#[tokio::test]
async fn very_long_lists_of_files_are_accepted_after_signing_in() {
    let service = TestService::new();
    let token = service.sign_in().await;
    let file = "node_modules/some-package/some-folder/some-file.js";
    let paths = vec![file; 100_000];
    let input = json!({ "repository": "/not/open", "paths": paths });

    let path = "/api/operations/repo.programs";
    let (_, error) = service.post(path, Some(&token), input.clone()).await;
    assert_eq!(error["code"], "repository_not_open");
    let (status, _) = service.post(path, None, input).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn nothing_under_api_answers_without_a_session() {
    let service = TestService::new();
    for path in [
        "/api/operations/app.info",
        "/api/operations/unknown",
        "/api/watch",
        "/api/anything/else",
    ] {
        for token in [None, Some("invented"), Some("")] {
            let (status, error) = service.post(path, token, json!({})).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path} {token:?}");
            assert_eq!(error["code"], "session_required");
        }
    }
}

#[tokio::test]
async fn changes_of_a_repository_are_streamed_to_the_browser() {
    let service = TestService::new();
    let token = service.sign_in().await;
    let test = TestRepository::with_commit();
    let watch = |repository: &Value| {
        let body = json!({ "repository": repository });
        service.answer(TestService::request("/api/watch", Some(&token), &body))
    };
    let closed = watch(&json!("/not/open")).await;
    assert_eq!(closed.status(), StatusCode::NOT_FOUND);

    let path = json!({ "path": test.work_tree() });
    let open = service.post("/api/operations/repo.open", Some(&token), path);
    let (_, repository) = open.await;
    let response = watch(&repository["id"]).await;
    assert_eq!(response.status(), StatusCode::OK);
    test.write("new.txt", "content");

    let mut lines = response.into_body().into_data_stream();
    let line = tokio::time::timeout(Duration::from_secs(10), lines.next()).await;
    let line = line.expect("a change should be reported").unwrap().unwrap();
    assert_eq!(line.last(), Some(&b'\n'));
    let change: Value = serde_json::from_slice(&line).unwrap();
    assert_eq!(change, json!({ "references": false, "files": true }));
}

#[tokio::test]
async fn login_code_cannot_be_reused() {
    let service = TestService::new();
    let code = json!({ "code": service.new_code() });

    let (first, _) = service.post("/api/session", None, code.clone()).await;
    let (second, error) = service.post("/api/session", None, code).await;

    assert_eq!(first, StatusCode::OK);
    assert_eq!(second, StatusCode::UNAUTHORIZED);
    assert_eq!(error["code"], "login_code_invalid");
}

#[tokio::test]
async fn failures_keep_the_shape_expected_by_the_interface() {
    let service = TestService::new();
    let token = service.sign_in().await;
    for (path, body, expected_status, expected_code) in [
        (
            "/api/operations/repo.launch",
            json!({}),
            StatusCode::NOT_FOUND,
            "operation_unknown",
        ),
        (
            "/api/operations/repo.open",
            json!({}),
            StatusCode::BAD_REQUEST,
            "operation_input_invalid",
        ),
        (
            "/api/anything",
            json!({}),
            StatusCode::NOT_FOUND,
            "operation_unknown",
        ),
    ] {
        let (status, error) = service.post(path, Some(&token), body).await;
        assert_eq!(
            (status, error["code"].as_str()),
            (expected_status, Some(expected_code)),
            "{path}"
        );
        assert!(error["requestId"].is_string());
    }

    // Una pagina di un altro sito può inviare un modulo, ma non dichiararlo come JSON.
    let form = Request::post("/api/operations/app.info")
        .header(header::HOST, "localhost:7420")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from("{}"))
        .unwrap();
    let (status, error) = service.send(form).await;
    assert_eq!(
        (status, error["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("operation_input_invalid"))
    );
}

#[tokio::test]
async fn requests_for_other_hosts_never_reach_the_routes() {
    let service = TestService::new();
    for path in ["/", "/api/session", "/assets/x.js"] {
        let request = Request::get(path)
            .header(header::HOST, "evil.test")
            .body(Body::empty())
            .unwrap();
        let (status, error) = service.send(request).await;
        assert_eq!(status, StatusCode::MISDIRECTED_REQUEST, "{path}");
        assert_eq!(error["code"], "request_rejected");
    }
}

#[tokio::test]
async fn every_answer_has_the_security_headers() {
    let service = TestService::new();
    for (path, host) in [
        ("/", "localhost:7420"),
        ("/api/x", "localhost:7420"),
        ("/", "evil.test"),
    ] {
        let request = Request::get(path)
            .header(header::HOST, host)
            .body(Body::empty())
            .unwrap();
        let response = service.router.clone().oneshot(request).await.unwrap();
        let headers = response.headers();
        let policy = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
        assert!(
            policy.contains("default-src 'none'") && !policy.contains("unsafe"),
            "{path} {host}"
        );
        assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert!(headers.contains_key(header::CACHE_CONTROL));
        // Su `localhost` bloccherebbe le altre app locali.
        assert!(!headers.contains_key(header::STRICT_TRANSPORT_SECURITY));
    }
}
