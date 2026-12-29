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
use crate::parts::AppParts;
use crate::settings::Settings;
use crate::state::AppState;

fn app() -> App {
    App::new(AppParts::of_this_computer(
        FolderAccess::Everywhere,
        Settings::forgetful(),
    ))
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
async fn commit_and_its_files_can_be_read() {
    let test = TestRepository::with_commit();
    test.write("README.md", "first\nsecond\n");
    test.commit("Second commit");
    test.write("README.md", "first\nsecond\nthird\n");
    let app = app();
    let repository = open(&app, test.work_tree()).await.unwrap()["id"].clone();
    let commit = test.git(&["rev-parse", "HEAD"]);
    let read = async |operation: &str, input: Value| {
        let mut input = input;
        input["repository"] = repository.clone();
        app.call(operation, input).await.unwrap()
    };

    let details = read("commit.show", json!({ "commit": commit })).await;
    assert_eq!(details["subject"], "Second commit");
    let files = read("commit.files", json!({ "commit": commit })).await;
    assert_eq!(files[0]["path"], "README.md");
    let counts = read("commit.line_counts", json!({ "commit": commit })).await;
    assert_eq!(counts[0]["lines"], json!({ "added": 1, "removed": 0 }));
    let file = json!({ "commit": commit, "path": "README.md" });
    let difference = read("diff.commit", file).await;
    assert_eq!(difference["parts"][1]["lines"], json!(["second"]));
    let difference = read("diff.unstaged", json!({ "path": "README.md" })).await;
    assert_eq!(difference["parts"][1]["lines"], json!(["third"]));
    let difference = read("diff.staged", json!({ "path": "README.md" })).await;
    assert_eq!(difference["kind"], "same_content");
}

#[tokio::test]
async fn bare_repository_opens_but_has_no_status() {
    let test = TestRepository::with_commit();
    let bare = test.parent().join("copy.git");
    test.git(&["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()]);
    let app = app();

    let repository = open(&app, &bare).await.unwrap();
    let error = app
        .call("repo.status", json!({ "repository": repository["id"] }))
        .await
        .unwrap_err();

    assert_eq!(repository["layout"]["kind"], "bare");
    assert_eq!(error.code, ErrorCode::RepositoryWithoutWorkTree);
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

/// Un file `.git` può indicare dati che stanno fuori dalle cartelle permesse.
#[tokio::test]
async fn repository_data_outside_the_allowed_folders_is_refused() {
    let secret = TestRepository::in_folder("secret");
    let allowed = tempfile::tempdir().unwrap();
    let access = FolderAccess::within(vec![allowed.path().to_owned()])
        .await
        .unwrap();
    let app = App::new(AppParts::of_this_computer(access, Settings::forgetful()));
    let link = format!("gitdir: {}", secret.work_tree().join(".git").display());
    std::fs::write(allowed.path().join(".git"), link).unwrap();

    let error = open(&app, allowed.path()).await.unwrap_err();

    assert_eq!(
        error.code,
        ErrorCode::RepositoryOutsideAllowedRoots,
        "{}",
        error.detail
    );
}

#[tokio::test]
async fn repository_replaced_after_opening_is_not_read() {
    let app = app();
    let test = TestRepository::with_commit();
    let other = TestRepository::in_folder("other");
    let repository = open(&app, test.work_tree()).await.unwrap();
    let git_dir = test.work_tree().join(".git");
    std::fs::rename(&git_dir, test.parent().join("moved")).unwrap();
    std::fs::write(
        &git_dir,
        format!("gitdir: {}", other.work_tree().join(".git").display()),
    )
    .unwrap();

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
        variables: Vec::new(),
    };
    let parts = AppParts::of_this_computer(FolderAccess::Everywhere, Settings::forgetful());
    let app = App::new(AppParts { search, ..parts });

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
