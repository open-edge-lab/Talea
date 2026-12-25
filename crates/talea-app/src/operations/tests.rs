//! Prove delle operazioni che ricordano scelte dell'utente.

use serde_json::{Value, json};
use talea_git::SearchEnvironment;
use talea_testkit::TestRepository;

use crate::{App, FolderAccess, Settings};

fn app(access: FolderAccess, settings: &Settings) -> App {
    App::new(SearchEnvironment::from_process(), access, settings.clone())
}

async fn open(app: &App, test: &TestRepository) -> Value {
    let input = json!({ "path": test.work_tree() });
    app.call("repo.open", input).await.unwrap()["id"].clone()
}

#[tokio::test]
async fn opened_repositories_become_recent_where_they_are_allowed() {
    let settings = Settings::forgetful();
    let (first, second) = (TestRepository::with_commit(), TestRepository::with_commit());
    let window = app(FolderAccess::Everywhere, &settings);
    for test in [&first, &second] {
        open(&window, test).await;
    }
    let recent = window.call("repo.recent", json!({})).await.unwrap();
    assert_eq!(recent.as_array().unwrap().len(), 2);

    // Il servizio web non deve rivelare percorsi fuori dalle proprie cartelle.
    let limited = FolderAccess::within(vec![first.parent().to_owned()]).await;
    let service = app(limited.unwrap(), &settings);
    let allowed = service.call("repo.recent", json!({})).await.unwrap();
    assert_eq!(allowed.as_array().unwrap().len(), 1);
    assert_eq!(allowed[0]["path"], json!(first.work_tree()));

    let forget = json!({ "path": allowed[0]["path"] });
    service.call("repo.forget", forget).await.unwrap();
    let recent = window.call("repo.recent", json!({})).await.unwrap();
    assert_eq!(recent[0]["path"], json!(second.work_tree()));
}

/// Con il filtro spento il file sembra modificato; con la fiducia dell'utente non più.
#[tokio::test]
async fn filters_run_only_in_a_trusted_repository() {
    let test = TestRepository::with_commit();
    test.git(&["config", "filter.upper.clean", "tr a-z A-Z"]);
    test.write(".gitattributes", "*.md filter=upper\n");
    test.git(&["add", "--renormalize", "--all"]);
    test.commit("Normalized");
    let app = app(FolderAccess::Everywhere, &Settings::forgetful());
    let id = open(&app, &test).await;
    let unstaged = async || {
        test.write("README.md", "first\n");
        let input = json!({ "repository": id });
        let status = app.call("repo.status", input).await.unwrap();
        status["unstaged"].as_array().unwrap().len()
    };
    let filters = async || {
        let input = json!({ "repository": id, "paths": ["README.md"] });
        app.call("repo.filters", input).await.unwrap()
    };

    assert_eq!(unstaged().await, 1);
    let asleep = json!({ "isTrusted": false, "names": ["upper"] });
    assert_eq!(filters().await, asleep);

    app.call("repo.trust", json!({ "repository": id }))
        .await
        .unwrap();
    assert_eq!(unstaged().await, 0);
    assert_eq!(filters().await["isTrusted"], true);

    app.call("repo.distrust", json!({ "repository": id }))
        .await
        .unwrap();
    assert_eq!(unstaged().await, 1);
}
