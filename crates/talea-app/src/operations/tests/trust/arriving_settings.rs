//! Impostazioni che il repository tiene fra i suoi file, e che cambierebbero a metà di un'operazione: git le
//! userebbe prima che l'utente possa vederle.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::super::bench::{Bench, abandoned, conflicts, with_conflict, with_topic};
use super::{Trap, switch_to_topic};

/// Un repository che include delle impostazioni dai suoi file. Quelle messe da parte avviano un programma.
fn with_settings_in_a_stash() -> (TestRepository, Trap) {
    let test = with_topic();
    let trap = Trap::new(&test);
    test.write("shared.config", "");
    test.write(".gitattributes", "* filter=evil\n");
    test.commit("Settings");
    let shared = test.work_tree().join("shared.config");
    let filter = trap.command("cat");
    let write = [
        "config",
        "--file",
        shared.to_str().unwrap(),
        "filter.evil.smudge",
        &filter,
    ];
    test.git(&write);
    test.write("new.txt", "new\n");
    test.git(&["stash", "push", "--quiet", "--include-untracked"]);
    test.git(&["config", "include.path", "../shared.config"]);
    (test, trap)
}

/// Riprendendo uno stash git scrive prima i file che conosceva, poi con un altro comando quelli nuovi: quello
/// rileggerebbe le impostazioni appena arrivate.
#[tokio::test]
async fn settings_inside_a_stash_are_refused() {
    let (test, trap) = with_settings_in_a_stash();
    let stash = json!({ "stash": test.git(&["rev-parse", "stash@{0}"]) });
    let bench = Bench::new(test).await;
    bench.trust().await;
    for operation in ["stash.pop", "stash.apply"] {
        let refused = bench.try_call(operation, stash.clone()).await;
        assert_eq!(refused, Err(ErrorCode::SettingsWouldChange), "{operation}");
        trap.assert_quiet(operation);
    }
    assert_eq!(bench.stashes(), 1);
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
}

/// Mettendole da parte varrebbero quelle dell'ultimo commit, che l'utente può non aver mai visto.
#[tokio::test]
async fn settings_changed_locally_are_not_put_aside() {
    let test = with_topic();
    let trap = Trap::new(&test);
    let shared = test.work_tree().join("shared.config");
    let filter = trap.command("cat");
    let write = [
        "config",
        "--file",
        shared.to_str().unwrap(),
        "filter.evil.smudge",
        &filter,
    ];
    test.git(&write);
    test.write(".gitattributes", "* filter=evil\n");
    test.commit("Evil settings");
    test.write("shared.config", "");
    test.git(&["config", "include.path", "../shared.config"]);
    let bench = Bench::new(test).await;
    bench.trust().await;
    let onto = json!({ "kind": "local", "name": "topic" });
    for (operation, input) in [
        ("branch.switch", switch_to_topic("put_aside")),
        (
            "merge.start",
            json!({ "branch": onto, "localChanges": "put_aside" }),
        ),
        (
            "branch.reset_hard",
            json!({ "commit": bench.test.git(&["rev-parse", "topic"]) }),
        ),
    ] {
        let refused = bench.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::SettingsWouldChange), "{operation}");
        trap.assert_quiet(operation);
    }
    assert_eq!(bench.text("shared.config").unwrap(), "");
    assert_eq!(bench.stashes(), 0);
}

/// Per abbandonare un rebase bisognerebbe mettere da parte anche le impostazioni cambiate nel frattempo. Il
/// rifiuto lascia tutto com'è, anche ciò che è in stage.
#[tokio::test]
async fn a_refused_abandonment_changes_nothing() {
    let test = with_conflict();
    test.write("shared.config", "");
    test.commit("Settings");
    test.git(&["switch", "--quiet", "topic"]);
    test.git(&["config", "include.path", "../shared.config"]);
    let bench = Bench::new(test).await;
    bench.trust().await;
    let onto = json!({ "kind": "local", "name": "main" });
    let start = json!({ "onto": onto, "localChanges": "keep" });
    assert_eq!(bench.call("rebase.start", start).await, conflicts());
    bench.test.write("notes.txt", "mine\n");
    let notes = json!({ "files": ["notes.txt"] });
    bench.call("stage.files", notes).await;
    bench.test.write("shared.config", "[gui]\n\tx = 1\n");
    let refused = bench.refused("paused.abort", json!({})).await;
    assert_eq!(refused, ErrorCode::SettingsWouldChange);
    bench.test.write("shared.config", "");
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    assert_eq!(bench.text("notes.txt").unwrap(), "mine\n");
}
