//! Operazioni che si fermano sui conflitti: come si concludono, si saltano o si abbandonano.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::bench::{Bench, done, merge_topic as merge, side, with_conflict};

fn rebase(local_changes: &str) -> Value {
    json!({ "onto": { "kind": "local", "name": "topic" }, "localChanges": local_changes })
}

fn conflicts() -> Value {
    json!({ "kind": "conflicts" })
}

#[tokio::test]
async fn a_merge_is_completed_and_undone_as_a_whole() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();

    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    let status = bench.status().await;
    assert_eq!(status["paused"]["kind"], "merge");
    assert_eq!(status["paused"]["from"], "topic");
    assert_eq!(status["conflicted"][0]["path"], "shared.txt");
    let early = bench.try_call("paused.continue", json!({})).await;
    assert_eq!(early, Err(ErrorCode::ConflictsLeft));

    for (choice, first) in [("ours", "MAIN"), ("theirs", "TOPIC"), ("ours", "MAIN")] {
        bench.call("conflict.choose", side(choice)).await;
        let status = bench.status().await;
        assert_eq!(status["conflicted"], json!([]));
        assert_eq!(
            status["resolved"],
            json!([{ "path": "shared.txt", "resolution": choice }])
        );
        let content = bench.test.read("shared.txt").unwrap();
        assert!(content.starts_with(first.as_bytes()), "{choice}");
    }
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    let git = |arguments: &[&str]| bench.test.git(arguments);
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Merge branch 'topic'");
    assert_eq!(git(&["log", "-1", "--format=%b"]), "");
    let status = bench.status().await;
    assert_eq!(status["paused"], Value::Null);
    assert_eq!(status["resolved"], json!([]));
    assert_eq!(bench.test.read("README.md").unwrap(), b"mine\n");
    // Un passo solo, scelte comprese.
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(
        undone["change"],
        json!({ "kind": "merged", "from": "topic" })
    );
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.next_undo().await, Value::Null);
}

/// Tutto torna com'era, anche se nel frattempo si sono modificati dei file già uniti.
async fn abandon(operation: &str, input: Value) {
    let test = with_conflict();
    if input["localChanges"] == "put_aside" {
        test.write("README.md", "staged\n");
        test.git(&["add", "README.md"]);
        test.write("README.md", "staged and changed\r\n");
    }
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    assert_eq!(bench.call(operation, input).await, conflicts());
    bench.call("conflict.choose", side("theirs")).await;
    bench.test.write("topic.txt", "changed while merging\n");
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.next_undo().await, Value::Null);
}

#[tokio::test]
async fn an_abandoned_merge_leaves_no_trace() {
    tokio::join!(
        abandon("merge.start", merge("keep")),
        abandon("merge.start", merge("put_aside")),
    );
}

#[tokio::test]
async fn an_abandoned_rebase_leaves_no_trace() {
    abandon("rebase.start", rebase("put_aside")).await;
}

/// Le modifiche messe da parte aspettano la fine dell'operazione, anche se Talea viene riavviata.
async fn wait_for_the_end(operation: &str, input: Value, is_restarted: bool) {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    test.write("new.txt", "new\n");
    let mut bench = Bench::new(test).await;
    let before = bench.picture();
    assert_eq!(bench.call(operation, input).await, conflicts());
    assert_eq!(bench.test.git(&["stash", "list"]).lines().count(), 1);
    if is_restarted {
        bench = bench.restarted().await;
    }
    bench.test.write("shared.txt", "resolved\n");
    let path = json!({ "path": "shared.txt" });
    bench.call("conflict.resolve", path).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.test.read("README.md").unwrap(), b"mine\n");
    assert_eq!(bench.test.read("new.txt").unwrap(), b"new\n");
    assert_eq!(bench.test.git(&["stash", "list"]), "");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

#[tokio::test]
async fn waiting_changes_come_back_after_a_merge() {
    wait_for_the_end("merge.start", merge("put_aside"), false).await;
}

#[tokio::test]
async fn waiting_changes_come_back_after_a_rebase() {
    wait_for_the_end("rebase.start", rebase("put_aside"), false).await;
}

#[tokio::test]
async fn waiting_changes_survive_a_restart() {
    wait_for_the_end("merge.start", merge("put_aside"), true).await;
}

/// Un rebase può fermarsi più volte. Un commit che resta vuoto sparisce, uno si può saltare.
#[tokio::test]
async fn a_rebase_stops_at_every_conflict() {
    let test = with_conflict();
    test.write("shared.txt", "MAIN AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Main again");
    test.write("last.txt", "last\n");
    test.commit("Last");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let subjects = || bench.test.git(&["log", "--format=%s"]).replace('\n', ", ");

    assert_eq!(
        bench.call("rebase.start", rebase("keep")).await,
        conflicts()
    );
    let paused = bench.status().await["paused"].clone();
    assert_eq!(paused["kind"], "rebase");
    assert_eq!(paused["branch"], "main");
    assert_eq!((&paused["step"], &paused["total"]), (&json!(1), &json!(3)));
    // La nostra parte è il branch su cui si riparte: il commit resta vuoto.
    bench.call("conflict.choose", side("ours")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, conflicts());
    let status = bench.status().await;
    assert_eq!(status["paused"]["step"], 2);
    assert_eq!(status["resolved"], json!([]), "a choice of the last step");
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    assert_eq!(subjects(), "Last, Topic, Second, First commit");
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(
        undone["change"],
        json!({ "kind": "rebased", "onto": "topic" })
    );
    assert_eq!(bench.picture(), before);
}

#[tokio::test]
async fn a_copied_commit_can_conflict_too() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let topic = bench.test.git(&["rev-parse", "topic"]);
    let input = json!({ "commit": topic, "localChanges": "put_aside" });

    let outcome = bench.call("commit.cherry_pick", input.clone()).await;
    assert_eq!(outcome, conflicts());
    assert_eq!(bench.status().await["paused"]["kind"], "cherry_pick");
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.test.git(&["log", "-1", "--format=%s"]), "Topic");
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(
        undone["change"],
        json!({ "kind": "cherry_picked", "subject": "Topic" })
    );
    assert_eq!(bench.picture(), before);

    // Tenendo tutto com'era non resta nulla da registrare.
    bench.call("commit.cherry_pick", input).await;
    bench.call("conflict.choose", side("ours")).await;
    std::fs::remove_file(bench.test.work_tree().join("topic.txt")).unwrap();
    bench.test.git(&["rm", "--quiet", "--cached", "topic.txt"]);
    let nothing = bench.call("paused.continue", json!({})).await;
    assert_eq!(nothing, json!({ "kind": "unchanged" }));
    assert_eq!(bench.picture(), before);
}

/// Un'operazione iniziata dal terminale si conclude da qui, e si può annullare.
#[tokio::test]
async fn operations_started_elsewhere_can_be_concluded_here() {
    let bench = Bench::new(with_conflict()).await;
    let before = bench.picture();
    let git = |arguments: &[&str]| {
        let _ = std::process::Command::new("git")
            .args(arguments)
            .current_dir(bench.test.work_tree())
            .envs(bench.test.variables())
            .output()
            .unwrap();
    };
    for (start, label) in [
        (
            ["merge", "topic"],
            json!({ "kind": "merged", "from": "topic" }),
        ),
        (
            ["rebase", "topic"],
            json!({ "kind": "rebased", "onto": "topic" }),
        ),
        (
            ["revert", "HEAD~1"],
            json!({ "kind": "reverted", "subject": "Second" }),
        ),
    ] {
        git(&start);
        let status = bench.status().await;
        assert_ne!(status["paused"], Value::Null, "{start:?}");
        bench.call("conflict.choose", side("theirs")).await;
        bench.call("paused.continue", json!({})).await;
        assert_eq!(bench.status().await["paused"], Value::Null, "{start:?}");
        let undone = bench.call("undo.last", json!({})).await;
        assert_eq!(undone["change"], label);
        assert_eq!(bench.picture(), before, "{start:?}");
        git(&start);
        bench.call("paused.abort", json!({})).await;
        assert_eq!(bench.picture(), before, "{start:?}");
    }
    let nothing = bench.try_call("paused.abort", json!({})).await;
    assert_eq!(nothing, Err(ErrorCode::NothingPaused));
}

#[tokio::test]
async fn nothing_else_starts_during_a_pause() {
    let bench = Bench::new(with_conflict()).await;
    bench.test.write("new.txt", "new\n");
    let files = json!({ "message": "New", "files": ["new.txt"] });
    bench.call("commit.create", files.clone()).await;
    bench.call("merge.start", merge("keep")).await;
    let head = bench.test.git(&["rev-parse", "HEAD"]);
    for (operation, input) in [
        ("merge.start", merge("keep")),
        ("rebase.start", rebase("put_aside")),
        (
            "branch.switch",
            json!({ "name": "topic", "localChanges": "keep" }),
        ),
        ("branch.reset", json!({ "commit": head })),
        ("branch.reset_hard", json!({ "commit": head })),
        ("discard.all", json!({})),
        ("stash.push", json!({ "message": null })),
        ("commit.create", files),
        ("undo.last", json!({})),
    ] {
        let refused = bench.refused(operation, input).await;
        assert_eq!(refused, ErrorCode::OperationPaused, "{operation}");
    }
    // Il commit di prima si può ancora annullare, dopo.
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.next_undo().await, "commit");
    let nothing = bench.try_call("paused.skip", json!({})).await;
    assert_eq!(nothing, Err(ErrorCode::NothingPaused));
}

/// Un hook che rifiuta il commit di unione lascia l'operazione in pausa: di solito c'è da correggere.
#[tokio::test]
async fn a_hook_can_refuse_the_end_of_a_merge() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    bench.user_hook("pre-commit", "echo 'broken tests' >&2; exit 1");
    let refused = bench.call("paused.continue", json!({})).await;
    assert_eq!(refused["kind"], "refused");
    assert!(refused["output"].as_str().unwrap().contains("broken tests"));
    assert_eq!(bench.status().await["paused"]["kind"], "merge");
    bench.user_hook("pre-commit", "exit 0");
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
}
