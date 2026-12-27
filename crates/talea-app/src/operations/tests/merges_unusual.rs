//! Unioni in repository configurati in modo poco comune: opzioni di un branch, file fuori dal disco, nomi strani.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, done, merge_topic as merge, with_conflict, with_two_stories};

/// Con `merge.log` l'elenco dei commit è già nel messaggio proposto.
#[tokio::test]
async fn the_list_of_commits_appears_once() {
    let test = with_two_stories();
    test.git(&["config", "merge.log", "true"]);
    let bench = Bench::new(test).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
    let message = bench.test.git(&["log", "-1", "--format=%B"]);
    assert_eq!(message.matches("* topic:").count(), 1, "{message}");
}

/// Una strategia scelta dall'utente per questo branch vale anche qui.
#[tokio::test]
async fn the_strategy_of_the_user_is_respected() {
    let bench = Bench::new(with_conflict()).await;
    let before = bench.picture();
    for (options, line) in [("-s ours", "MAIN\n"), ("-X theirs", "TOPIC\n")] {
        let setting = ["config", "branch.main.mergeOptions", options];
        bench.test.git(&setting);
        bench.trust().await;
        let outcome = bench.call("merge.start", merge("keep")).await;
        assert_eq!(outcome, done(false), "{options}");
        let shared = bench.text("shared.txt").unwrap();
        assert!(shared.starts_with(line), "{options}: {shared}");
        let has_topic = options.contains("theirs");
        assert_eq!(bench.text("topic.txt").is_some(), has_topic, "{options}");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.picture(), before, "{options}");
    }
}

/// Le altre opzioni non cambiano il risultato, e valgono per il commit.
#[tokio::test]
async fn harmless_options_of_a_branch_are_respected() {
    let bench = Bench::new(with_two_stories()).await;
    let setting = ["config", "branch.main.mergeOptions", "--signoff --log"];
    bench.test.git(&setting);
    bench.trust().await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
    let message = bench.test.git(&["log", "-1", "--format=%B"]);
    assert!(message.contains("Signed-off-by: "), "{message}");
}

/// Con una strategia dell'utente, se git non riesce torna indietro da sé: una modifica che non conosce sparirebbe, anche in
/// un file che l'unione non riguarda.
#[tokio::test]
async fn hidden_changes_stop_a_merge_that_git_would_take_back() {
    let test = with_conflict();
    test.write("README.md", "hidden\n");
    test.git(&["update-index", "--assume-unchanged", "README.md"]);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    for options in ["-s resolve", "-Xpatience"] {
        let setting = ["config", "branch.main.mergeOptions", options];
        bench.test.git(&setting);
        bench.trust().await;
        let outcome = bench.try_call("merge.start", merge("keep")).await;
        if outcome != Err(ErrorCode::HiddenChangesInTheWay) {
            // Questa versione di git non torna indietro, e si ferma sul conflitto.
            assert_eq!(outcome.unwrap()["kind"], "conflicts", "{options}");
            bench.call("paused.abort", json!({})).await;
        }
        assert_eq!(bench.picture(), before, "{options}");
    }
}

/// Il conflitto è in un file che uno sparse checkout tiene fuori dal disco: per risolverlo a mano ci deve essere.
#[tokio::test]
async fn a_conflict_outside_a_sparse_checkout_can_be_resolved() {
    let test = with_conflict();
    test.write("inside/file.txt", "inside\n");
    test.git(&["switch", "--quiet", "--create", "far", "HEAD"]);
    test.write("outside/file.txt", "base\n");
    test.commit("Base");
    test.git(&["branch", "other"]);
    test.write("outside/file.txt", "MAIN\n");
    test.commit("Mine");
    test.git(&["switch", "--quiet", "other"]);
    test.write("outside/file.txt", "TOPIC\n");
    test.commit("Theirs");
    test.git(&["switch", "--quiet", "far"]);
    test.git(&["sparse-checkout", "set", "--cone", "inside"]);
    let bench = Bench::new(test).await;
    assert_eq!(bench.text("outside/file.txt"), None);
    let other = json!({ "branch": { "kind": "local", "name": "other" }, "localChanges": "keep" });
    let outcome = bench.call("merge.start", other).await;
    assert_eq!(outcome["kind"], "conflicts");
    let shown = bench.text("outside/file.txt").unwrap();
    assert!(shown.contains("<<<<<<<") && shown.contains("MAIN\n") && shown.contains("TOPIC\n"));
    bench.test.write("outside/file.txt", "both\n");
    let resolved = json!({ "path": "outside/file.txt" });
    bench.call("conflict.resolve", resolved).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    let joined = bench.test.git(&["show", "HEAD:outside/file.txt"]);
    assert_eq!(joined, "both");
}

/// Un nome che non è testo: il conflitto va registrato con il nome vero, o nel commit finirebbero i suoi segni.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_name_that_is_not_text_keeps_its_bytes() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let test = with_conflict();
    let name = OsStr::from_bytes(b"caf\xe9.txt");
    let file = test.work_tree().join(name);
    let write = |text: &str| std::fs::write(&file, text).unwrap();
    write("MAIN\n");
    let names = std::fs::read_dir(test.work_tree()).unwrap();
    if !names
        .into_iter()
        .any(|entry| entry.unwrap().file_name() == name)
    {
        // Questo disco li cambia: succede in WSL.
        return;
    }
    test.commit("Mine");
    test.git(&["switch", "--quiet", "topic"]);
    write("TOPIC\n");
    test.commit("Theirs");
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome["kind"], "conflicts");
    let unmerged = bench.test.git(&["diff", "--name-only", "--diff-filter=U"]);
    assert_eq!(unmerged, "\"caf\\351.txt\"\nshared.txt");
}

/// Windows non può scrivere un file che si chiama così: l'altro branch viene da Linux.
#[cfg(windows)]
#[tokio::test]
async fn a_name_windows_does_not_allow_stops_the_merge() {
    let test = with_conflict();
    test.git(&["switch", "--quiet", "topic"]);
    let blob = test.git(&["rev-parse", "HEAD:topic.txt"]);
    let entry = format!("100644,{blob},aux.c");
    test.git(&["config", "core.protectNTFS", "false"]);
    test.git(&["update-index", "--add", "--cacheinfo", &entry]);
    test.git(&["commit", "--quiet", "--message", "Reserved"]);
    test.git(&["config", "--unset", "core.protectNTFS"]);
    test.git(&["switch", "--quiet", "--force", "main"]);
    let bench = Bench::new(test).await;
    let refused = bench.refused("merge.start", merge("keep")).await;
    assert_eq!(refused, ErrorCode::GitCommandFailed);
    assert_eq!(bench.status().await["paused"], json!(null));
}

/// Finché non si registra nessun file, git può non avere ancora uno stage.
#[tokio::test]
async fn a_branch_without_files_can_be_merged() {
    let test = TestRepository::unborn();
    let empty = ["commit", "--quiet", "--allow-empty", "--message"];
    test.git(&[&empty[..], &["Nothing"]].concat());
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&[&empty[..], &["Nothing again"]].concat());
    std::fs::remove_file(test.work_tree().join(".git/index")).unwrap();
    let bench = Bench::new(test).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
    assert_eq!(bench.text("topic.txt").as_deref(), Some("topic\n"));
}
