//! Prove delle operazioni che ricordano scelte dell'utente.

mod abandoning;
mod abandoning_choices;
#[cfg(windows)]
mod abandoning_failed;
mod abandoning_renames;
mod abandoning_replaced;
mod abandoning_shapes;
mod abandoning_work;
mod accounts;
mod addresses;
mod already_undone;
mod bench;
mod beside_others;
mod between_commits;
mod both_sides;
mod branches;
mod choices;
mod cloning;
mod closed;
mod command_log;
mod commits;
mod commits_beside;
mod composed;
mod contents;
mod continuing;
mod crashes;
mod discards;
mod editors;
mod exact_moments;
#[cfg(windows)]
mod files_in_use;
mod foreign_references;
mod giving_up;
mod giving_up_halfway;
mod giving_up_work;
mod hosted;
mod late_hooks;
mod lines;
mod meanwhile;
mod meanwhile_refused;
mod meanwhile_returning;
mod meanwhile_undone;
mod merge_losses;
mod merge_stops;
mod merges;
mod merges_halfway;
mod merges_interfered;
mod merges_unusual;
mod messages_kept;
mod names_on_disk;
mod network;
mod notebooks_aside;
mod notebooks_back;
mod overtaken_choices;
mod own_changes;
mod parked_and_touched;
mod parking;
mod parking_twice;
mod partial_discards;
mod paused;
mod pausing_around;
mod pictures;
mod pulling;
mod pushing;
mod refused_merges;
mod remote_settings;
mod renamed_folders;
mod replays;
mod requests;
mod rewritten_files;
mod same_names;
mod saved_meanwhile;
mod skipping;
mod sparse;
mod stashes;
mod stashes_already_there;
mod stashes_ignored;
mod taken_back;
mod taken_back_paused;
mod team;
mod trust;
mod undoing;
#[cfg(windows)]
mod undoing_held;
mod undoing_later;
mod undoing_shapes;
mod undoing_whole;
mod untouched;
mod waiting;
mod windows_lines;
mod without_reflog;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use crate::{App, AppParts, FolderAccess, Settings};

fn app(access: FolderAccess, settings: &Settings) -> App {
    App::new(AppParts::of_this_computer(access, settings.clone()))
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

    // Neppure cambiarli: chiedere di togliere il secondo non ha effetto.
    for test in [&first, &second] {
        let forget = json!({ "path": test.work_tree() });
        service.call("repo.forget", forget).await.unwrap();
    }
    let recent = window.call("repo.recent", json!({})).await.unwrap();
    assert_eq!(recent[0]["path"], json!(second.work_tree()));
}

#[tokio::test]
async fn work_trees_outside_the_allowed_folders_are_not_revealed() {
    let test = TestRepository::with_commit();
    let outside = TestRepository::unborn();
    let elsewhere = outside.parent().join("linked");
    let beside = test.parent().join("beside");
    let list = async |access: FolderAccess| {
        let app = app(access, &Settings::forgetful());
        let input = json!({ "repository": open(&app, &test).await });
        let references = app.call("refs.list", input).await.unwrap();
        references["workTrees"].as_array().unwrap().len()
    };
    let allowed = FolderAccess::within(vec![test.parent().to_owned()]).await;
    let allowed = allowed.unwrap();

    let add = |path: &std::path::Path| {
        test.git(&["worktree", "add", "--quiet", path.to_str().unwrap()]);
    };
    add(&elsewhere);
    assert_eq!(list(FolderAccess::Everywhere).await, 2);
    assert_eq!(list(allowed.clone()).await, 0);
    add(&beside);
    assert_eq!(list(FolderAccess::Everywhere).await, 3);
    assert_eq!(list(allowed).await, 2);
}

/// Un hook partirebbe con il primo commit: prima di ogni modifica l'utente deve averlo visto.
#[tokio::test]
async fn a_repository_with_programs_changes_only_after_trust() {
    let test = TestRepository::with_commit();
    test.write("README.md", "changed\n");
    let app = app(FolderAccess::Everywhere, &Settings::forgetful());
    let id = open(&app, &test).await;
    let stage = json!({ "repository": id, "files": ["README.md"] });
    let staged = async || {
        let status = app.call("repo.status", json!({ "repository": id }));
        status.await.unwrap()["staged"].as_array().unwrap().len()
    };

    // Senza programmi suoi non c'è nulla da chiedere.
    app.call("stage.files", stage.clone()).await.unwrap();
    assert_eq!(staged().await, 1);
    app.call("unstage.files", stage.clone()).await.unwrap();
    assert_eq!(staged().await, 0);

    test.git(&["config", "core.hooksPath", ".husky"]);
    let refused = app.call("stage.files", stage.clone()).await.unwrap_err();
    assert_eq!(refused.code, ErrorCode::ProgramsNotTrusted);
    assert_eq!(staged().await, 0);

    let input = json!({ "repository": id, "paths": [] });
    let programs = app.call("repo.programs", input).await.unwrap();
    let trust = json!({ "repository": id, "programs": programs["programs"] });
    app.call("repo.trust", trust).await.unwrap();
    app.call("stage.files", stage).await.unwrap();
    assert_eq!(staged().await, 1);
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
    let programs = async || {
        let input = json!({ "repository": id, "paths": ["README.md"] });
        app.call("repo.programs", input).await.unwrap()
    };

    assert_eq!(unstaged().await, 1);
    let asleep = programs().await;
    assert_eq!(asleep["usesFilters"], true);
    assert_eq!(asleep["isTrusted"], false);
    // Prima di decidere, l'utente vede il comando che partirebbe.
    let command = json!({
        "kind": "program",
        "origin": "filter.upper.clean",
        "command": "tr a-z A-Z",
        "version": null,
        "isFromRepository": true,
    });
    assert_eq!(asleep["programs"][0], command);

    let trust = json!({ "repository": id, "programs": asleep["programs"] });
    // Fra la domanda e la risposta il repository potrebbe aver scelto altro.
    test.git(&["config", "filter.upper.clean", "tr a-z C-Z"]);
    let refused = app.call("repo.trust", trust.clone()).await.unwrap_err();
    assert_eq!(refused.code, ErrorCode::ProgramsChanged);
    test.git(&["config", "filter.upper.clean", "tr a-z A-Z"]);

    app.call("repo.trust", trust).await.unwrap();
    assert_eq!(unstaged().await, 0);
    assert_eq!(programs().await["isTrusted"], true);

    // Con un comando diverso si torna a chiedere, e se torna quello di prima la fiducia vale ancora.
    test.git(&["config", "filter.upper.clean", "tr a-z B-Z"]);
    assert_eq!(unstaged().await, 1);
    assert_eq!(programs().await["isTrusted"], false);
    test.git(&["config", "filter.upper.clean", "tr a-z A-Z"]);
    assert_eq!(unstaged().await, 0);

    app.call("repo.distrust", json!({ "repository": id }))
        .await
        .unwrap();
    assert_eq!(unstaged().await, 1);
}
