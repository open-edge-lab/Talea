//! Operazioni abbandonate: torna tutto com'era, tranne ciò che l'utente ha fatto nel frattempo.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::{
    Bench, abandoned, blocked, conflicts, merge_topic as merge, rebase_topic as rebase, side,
    with_conflict, with_topic,
};

/// Come `with_conflict`, ma `topic` elimina anche `old.txt`.
fn with_deletion() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.write("old.txt", "old\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.git(&["rm", "--quiet", "old.txt"]);
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    test
}

/// Le tre operazioni che possono fermarsi, partendo da `main`.
fn every_operation(test: &TestRepository) -> [(&'static str, Value); 3] {
    let topic = test.git(&["rev-parse", "topic"]);
    let copy = json!({ "commit": topic, "localChanges": "put_aside" });
    [
        ("merge.start", merge("put_aside")),
        ("rebase.start", rebase("put_aside")),
        ("commit.cherry_pick", copy),
    ]
}

/// Git non torna indietro se dovrebbe sovrascrivere un file nuovo: l'operazione resta in pausa, e le
/// modifiche messe da parte continuano ad aspettare.
#[tokio::test]
async fn a_new_file_in_the_way_is_named() {
    for index in 0..3 {
        let test = with_deletion();
        test.write("README.md", "mine\n");
        let (operation, input) = every_operation(&test)[index].clone();
        let bench = Bench::new(test).await;
        let before = bench.picture();
        assert_eq!(bench.call(operation, input).await, conflicts());
        bench.test.write("old.txt", "saved again by an editor\n");

        let refused = bench.call("paused.abort", json!({})).await;

        assert_eq!(refused, blocked(&["old.txt"]), "{operation}");
        assert_ne!(bench.status().await["paused"], Value::Null, "{operation}");
        assert_eq!(bench.text("old.txt").unwrap(), "saved again by an editor\n");
        assert_eq!(bench.stashes(), 1, "{operation}");
        std::fs::remove_file(bench.test.work_tree().join("old.txt")).unwrap();
        assert_eq!(
            bench.call("paused.abort", json!({})).await,
            abandoned(false)
        );
        assert_eq!(bench.picture(), before, "{operation}");
    }
}

/// Un file aperto in un altro programma: si può riprovare, e alla fine non manca nulla.
#[cfg(windows)]
#[tokio::test]
async fn a_file_in_use_does_not_lose_anything() {
    for (index, held) in [
        (0, "shared.txt"),
        (1, "shared.txt"),
        (2, "shared.txt"),
        (0, "topic.txt"),
    ] {
        let test = with_conflict();
        test.write("README.md", "mine\n");
        let (operation, input) = every_operation(&test)[index].clone();
        let bench = Bench::new(test).await;
        let before = bench.picture();
        bench.call(operation, input).await;
        let file = bench.hold(held);
        let first = bench.try_call("paused.abort", json!({})).await;
        drop(file);
        if bench.status().await["paused"] != Value::Null {
            assert_eq!(bench.stashes(), 1, "{operation}: {first:?}");
            assert_eq!(
                bench.call("paused.abort", json!({})).await,
                abandoned(false)
            );
        }
        assert_eq!(
            bench.text("README.md").unwrap(),
            "mine\n",
            "{operation}: {first:?}"
        );
        if bench.text("topic.txt").is_none() {
            assert_eq!(bench.picture(), before, "{operation}: {first:?}");
        }
    }
}

/// Abbandonando o saltando si rinuncia al conflitto, non al resto.
#[tokio::test]
async fn what_the_user_did_in_the_meantime_stays() {
    for index in 0..3 {
        for end in ["paused.abort", "paused.skip"] {
            let test = with_conflict();
            let (operation, input) = every_operation(&test)[index].clone();
            if operation == "merge.start" && end == "paused.skip" {
                continue;
            }
            let bench = Bench::new(test).await;
            bench.call(operation, input).await;
            bench.call("conflict.choose", side("theirs")).await;
            bench.test.write("notes.txt", "written during the pause\n");
            bench.test.write("README.md", "changed during the pause\n");
            let staged = json!({ "files": ["notes.txt", "README.md"] });
            bench.call("stage.files", staged).await;
            bench.test.write("later.txt", "never staged\n");

            let mut outcome = bench.call(end, json!({})).await;
            if outcome["kind"] == "blocked" {
                // Saltando un commit un rebase le butterebbe via: prima vanno messe al sicuro.
                assert_eq!((operation, end), ("rebase.start", "paused.skip"));
                assert_eq!(outcome, blocked(&["README.md", "notes.txt"]));
                outcome = bench.call("paused.abort", json!({})).await;
            }

            assert_ne!(outcome["kind"], "blocked", "{operation}, {end}");
            assert_eq!(bench.status().await["paused"], Value::Null);
            for (name, content) in [
                ("notes.txt", "written during the pause\n"),
                ("README.md", "changed during the pause\n"),
                ("later.txt", "never staged\n"),
            ] {
                let found = bench.text(name);
                assert_eq!(found.as_deref(), Some(content), "{operation}, {end}");
            }
            assert_eq!(bench.subjects(), "Main, Second, First commit");
            assert!(bench.text("shared.txt").unwrap().starts_with("MAIN"));
            assert_eq!(bench.stashes(), 0);
        }
    }
}

/// Un commit fatto dal terminale durante la pausa resta: git non sa se toglierlo, e Talea lo dice.
#[tokio::test]
async fn commits_made_during_a_pause_are_mentioned() {
    let test = with_topic();
    test.git(&["switch", "--quiet", "topic"]);
    test.write("c.txt", "c\n");
    test.commit("Third");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    let bench = Bench::new(test).await;
    bench.terminal(&["cherry-pick", "topic~1", "topic"]);
    bench.test.write("shared.txt", "both\n");
    bench.terminal(&["commit", "--quiet", "--all", "--no-edit"]);
    let outcome = bench.call("paused.abort", json!({})).await;
    let kept = json!({ "kind": "done", "isWorkStashed": false, "isBranchBack": false });
    assert_eq!(outcome, kept);
    assert_eq!(bench.subjects(), "Topic, Main, Second, First commit");
    assert_eq!(bench.status().await["paused"], Value::Null);
}

/// Un commit copiato su un branch che non ne ha ancora.
#[tokio::test]
async fn a_copy_on_a_branch_without_commits_can_be_abandoned_or_concluded() {
    let test = with_topic();
    let topic = test.git(&["rev-parse", "topic"]);
    test.git(&["switch", "--quiet", "--orphan", "fresh"]);
    let bench = Bench::new(test).await;
    let input = json!({ "commit": topic, "localChanges": "keep" });
    assert_eq!(
        bench.call("commit.cherry_pick", input.clone()).await,
        conflicts()
    );
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    let status = bench.status().await;
    assert_eq!(status["paused"], Value::Null);
    assert_eq!(status["head"]["kind"], "unborn");
    assert_eq!(
        (&status["staged"], &status["conflicted"]),
        (&json!([]), &json!([]))
    );

    bench.call("commit.cherry_pick", input).await;
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(
        bench.call("paused.continue", json!({})).await["kind"],
        "done"
    );
    // Prima non c'era nessun commit a cui tornare.
    assert_eq!(bench.next_undo().await, Value::Null);
}

/// La richiesta vale per ciò che l'utente ha davanti: con due clic non si saltano due commit.
#[tokio::test]
async fn a_request_about_another_pause_is_refused() {
    let test = with_conflict();
    test.write("shared.txt", "MAIN AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Main again");
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("keep")).await;
    let seen = json!({ "paused": bench.status().await["paused"] });
    assert_eq!(bench.call("paused.skip", seen.clone()).await, conflicts());
    let again = bench.try_call("paused.skip", seen).await;
    assert_eq!(again, Err(talea_core::ErrorCode::FilesChanged));
    assert_eq!(bench.status().await["paused"]["step"], 2);
}
