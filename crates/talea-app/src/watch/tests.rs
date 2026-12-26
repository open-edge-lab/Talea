//! Prove con file veri: il sistema può raggruppare gli avvisi, ma non deve perderne.

use std::time::Duration;

use serde_json::json;
use talea_core::RepositoryId;
use talea_git::SearchEnvironment;
use talea_testkit::TestRepository;

use super::{RepositoryChange, RepositoryWatch};
use crate::{App, FolderAccess, Settings};

const PATIENCE: Duration = Duration::from_secs(10);
/// Abbastanza lungo da raccogliere tutti gli avvisi di ciò che è già successo.
const QUIET: Duration = Duration::from_millis(1500);

async fn open(app: &App, test: &TestRepository) -> RepositoryId {
    let path = json!({ "path": test.work_tree() });
    let repository = app.call("repo.open", path).await.unwrap();
    serde_json::from_value(repository["id"].clone()).unwrap()
}

fn app() -> App {
    App::new(
        SearchEnvironment::from_process(),
        FolderAccess::Everywhere,
        Settings::forgetful(),
    )
}

/// Unisce gli avvisi finché non torna la calma.
async fn collect(watch: &mut RepositoryWatch) -> RepositoryChange {
    let first = tokio::time::timeout(PATIENCE, watch.changed()).await;
    let mut all = first.expect("a change should be reported").unwrap();
    while let Ok(Some(change)) = tokio::time::timeout(QUIET, watch.changed()).await {
        all = all.or(change);
    }
    all
}

#[tokio::test]
async fn commits_and_saved_files_are_reported() {
    let test = TestRepository::with_commit();
    let app = app();
    let id = open(&app, &test).await;
    let mut first = app.watch(&id).await.unwrap();
    let mut second = app.watch(&id).await.unwrap();

    test.write("folder/new.txt", "content");
    if cfg!(target_os = "linux") {
        // Lì si osservano solo i dati di git: conta quando il file va in stage.
        test.git(&["add", "--all"]);
    }
    let files = RepositoryChange {
        references: false,
        files: true,
    };
    assert_eq!(collect(&mut first).await, files);
    assert_eq!(collect(&mut second).await, files);

    drop(first);
    test.commit("From a terminal");
    assert!(collect(&mut second).await.references);
}

/// Altrimenti ogni avviso ne farebbe nascere un altro, all'infinito.
#[tokio::test]
async fn reading_a_repository_is_not_a_change() {
    let test = TestRepository::with_commit();
    test.write("README.md", "changed");
    let app = app();
    let id = open(&app, &test).await;
    let mut watch = app.watch(&id).await.unwrap();
    for operation in ["repo.status", "refs.list", "history.authors"] {
        app.call(operation, json!({ "repository": id }))
            .await
            .unwrap();
    }
    let input = json!({ "repository": id, "path": "README.md" });
    app.call("diff.unstaged", input).await.unwrap();

    let change = tokio::time::timeout(QUIET, watch.changed()).await;
    assert!(change.is_err(), "{change:?}");
}

/// Un collegamento fra i dati di git non deve far osservare il resto del disco.
#[cfg(unix)]
#[tokio::test]
async fn links_are_not_followed() {
    let test = TestRepository::with_commit();
    let outside = test.parent().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, test.work_tree().join(".git/refs/outside")).unwrap();
    let app = app();
    let id = open(&app, &test).await;
    let mut watch = app.watch(&id).await.unwrap();

    std::fs::write(outside.join("new"), "content").unwrap();

    let reported = tokio::time::timeout(QUIET, watch.changed()).await;
    assert!(reported.is_err(), "a folder outside is being watched");
}
