use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use talea_core::{ErrorCode, OperationError, Risk};
use talea_git::SearchEnvironment;
use talea_testkit::TestRepository;

use super::App;
use crate::folder_access::FolderAccess;
use crate::operation::{Operation, OperationVisitor};
use crate::state::AppState;

fn app() -> App {
    App::new(SearchEnvironment::from_process(), FolderAccess::Everywhere)
}

async fn open(app: &App, folder: &Path) -> Result<Value, talea_core::AppError> {
    app.call("repo.open", json!({ "path": folder })).await
}

#[tokio::test]
async fn opened_repository_can_be_read_by_its_id() {
    let test = TestRepository::with_commit();
    test.write("new.txt", "content");
    let app = app();

    let repository = open(&app, test.work_tree()).await.unwrap();
    let status = app
        .call("repo.status", json!({ "repository": repository["id"] }))
        .await
        .unwrap();

    assert_eq!(repository["name"], "repository");
    assert_eq!(status["head"]["kind"], "branch");
    assert_eq!(status["head"]["name"], "main");
    assert_eq!(status["untracked"], json!(["new.txt"]));
}

#[tokio::test]
async fn expected_failures_have_their_own_code() {
    let app = app();
    let empty = tempfile::tempdir().unwrap();
    for (name, input, expected) in [
        ("repo.launch", json!({}), ErrorCode::OperationUnknown),
        ("repo.open", json!({}), ErrorCode::OperationInputInvalid),
        (
            "repo.open",
            json!({ "path": empty.path(), "force": true }),
            ErrorCode::OperationInputInvalid,
        ),
        (
            "repo.open",
            json!({ "path": empty.path() }),
            ErrorCode::RepositoryNotFound,
        ),
        (
            "repo.open",
            json!({ "path": empty.path().join("missing") }),
            ErrorCode::PathNotFound,
        ),
        (
            "repo.open",
            json!({ "path": "relative" }),
            ErrorCode::PathNotFound,
        ),
        (
            "repo.status",
            json!({ "repository": "/never/opened" }),
            ErrorCode::RepositoryNotOpen,
        ),
    ] {
        let error = app.call(name, input.clone()).await.unwrap_err();
        assert_eq!(error.code, expected, "{name} {input}: {}", error.detail);
    }
}

#[tokio::test]
async fn repository_deleted_after_opening_is_reported_as_missing() {
    let app = app();
    let test = TestRepository::with_commit();
    let repository = open(&app, test.work_tree()).await.unwrap();
    drop(test);

    let error = app
        .call("repo.status", json!({ "repository": repository["id"] }))
        .await
        .unwrap_err();

    assert_eq!(error.code, ErrorCode::PathNotFound, "{}", error.detail);
}

#[tokio::test]
async fn missing_git_is_described_instead_of_failing() {
    let search = SearchEnvironment {
        explicit: None,
        path: "".into(),
        known_folders: Vec::new(),
    };
    let app = App::new(search, FolderAccess::Everywhere);

    let info = app.call("app.info", json!({})).await.unwrap();

    assert_eq!(info["name"], "Talea");
    assert_eq!(info["git"]["kind"], "unavailable");
    assert_eq!(info["git"]["code"], "git_not_found");
}

#[tokio::test]
async fn every_request_has_a_different_id() {
    let app = app();
    let first = app.call("missing", json!({})).await.unwrap_err();
    let second = app.call("missing", json!({})).await.unwrap_err();
    assert_ne!(first.request_id, second.request_id);
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Broken {}

impl Operation for Broken {
    const NAME: &'static str = "test.broken";
    const RISK: Risk = Risk::Read;
    type Output = ();

    async fn run(self, _state: &AppState) -> Result<(), OperationError> {
        panic!("bug in the operation");
    }
}

#[tokio::test]
async fn bug_in_an_operation_becomes_an_internal_error() {
    let mut app = app();
    app.registry.visit::<Broken>();

    let error = app.call("test.broken", json!({})).await.unwrap_err();

    assert_eq!(error.code, ErrorCode::Internal);
    assert!(
        app.call("app.info", json!({})).await.is_ok(),
        "the app must keep working"
    );
}

static READ_FINISHED: AtomicBool = AtomicBool::new(false);
static WRITE_FINISHED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Deserialize, JsonSchema)]
struct SlowRead {}

impl Operation for SlowRead {
    const NAME: &'static str = "test.slow_read";
    const RISK: Risk = Risk::Read;
    type Output = ();

    async fn run(self, _state: &AppState) -> Result<(), OperationError> {
        tokio::time::sleep(Duration::from_millis(100)).await;
        READ_FINISHED.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SlowWrite {}

impl Operation for SlowWrite {
    const NAME: &'static str = "test.slow_write";
    const RISK: Risk = Risk::LocalWrite;
    type Output = ();

    async fn run(self, _state: &AppState) -> Result<(), OperationError> {
        tokio::time::sleep(Duration::from_millis(100)).await;
        WRITE_FINISHED.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn abandoned_reads_stop_but_writes_are_completed() {
    let mut app = app();
    app.registry.visit::<SlowRead>();
    app.registry.visit::<SlowWrite>();

    for name in ["test.slow_read", "test.slow_write"] {
        let abandoned = tokio::time::timeout(Duration::from_millis(20), app.call(name, json!({})));
        assert!(abandoned.await.is_err());
    }
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert!(!READ_FINISHED.load(Ordering::SeqCst));
    assert!(WRITE_FINISHED.load(Ordering::SeqCst));
}
