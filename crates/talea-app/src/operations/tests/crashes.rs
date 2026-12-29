//! Talea che si chiude, o un hook interrotto, nel momento peggiore.

use std::time::Duration;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};
use talea_testkit::TestRepository;
use tokio::runtime::Runtime;

use super::bench::{
    Bench, done, merge_topic as merge, rebase_topic as rebase, side, with_conflict,
    with_two_stories,
};

/// Chiude Talea appena un hook crea `running`; git finisce comunque il suo comando.
fn closed_during(
    test: TestRepository,
    hook: (&str, &str),
    prepare: &[(&str, Value)],
    operation: &str,
    input: Value,
) -> TestRepository {
    let runtime = Runtime::new().unwrap();
    let bench = runtime.block_on(async {
        let bench = Bench::new(test).await;
        for (operation, input) in prepare {
            if *operation == "write" {
                bench.test.write("README.md", input.as_str().unwrap());
            } else {
                bench.call(operation, input.clone()).await;
            }
        }
        bench.user_hook(hook.0, hook.1);
        tokio::select! {
            outcome = bench.try_call(operation, input) => panic!("too fast: {outcome:?}"),
            () = bench.test.wait_for("running") => {}
        }
        bench
    });
    runtime.shutdown_background();
    let test = bench.test;
    // Dopo l'hook git ha ancora da scrivere: con il computer occupato può volerci un po'.
    let is_busy = || {
        let left = [".git/index.lock", ".git/rebase-merge"];
        left.iter().any(|name| test.work_tree().join(name).exists())
    };
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(200));
        if !is_busy() {
            break;
        }
    }
    std::thread::sleep(Duration::from_secs(1));
    let global = test.global_config();
    let global = global.to_str().unwrap();
    test.git(&["config", "--file", global, "--unset", "core.hooksPath"]);
    test
}

/// Talea si chiude mentre abbandona un rebase: le modifiche fatte durante la pausa sono in uno stash.
#[test]
fn work_of_a_pause_is_offered_afterwards() {
    let test = with_conflict();
    let prepare = [
        ("rebase.start", rebase("keep")),
        ("write", json!("written during the pause\n")),
    ];
    // `git rebase --abort` sposta HEAD: Talea si chiude lì.
    let script = "if [ \"$1\" = prepared ] && grep -q HEAD; then \
        [ -e ../running ] || { touch ../running; sleep 1; }; fi; exit 0";
    let hook = ("reference-transaction", script);
    let paused = json!({});
    let test = closed_during(test, hook, &prepare, "paused.abort", paused);
    Runtime::new().unwrap().block_on(async {
        let bench = Bench::new(test).await;
        let left = bench.left_behind().await;
        assert_eq!(bench.call("stash.pop", left).await, done(false));
        let readme = bench.text("README.md").unwrap();
        assert_eq!(readme, "written during the pause\n");
    });
}

/// Talea si chiude mentre toglie le modifiche dalla cartella: riaprendola, "Riprendile" deve funzionare.
#[tokio::test]
async fn half_cleared_work_can_be_taken_back() {
    // L'appunto c'è già. Se ne sta per andare il primo file, o il secondo.
    for taken in [1, 2] {
        let test = with_two_stories();
        test.write("README.md", "mine\n");
        test.write("new.txt", "new\n");
        let mut bench = Bench::new(test).await;
        let closing = Faults::at(Step::Writing, taken, Fault::Close);
        let merging = bench.try_call("merge.start", merge("put_aside"));
        assert_eq!(closing.during(merging).await, None);
        bench.restart().await;
        let left = bench.left_behind().await;
        assert_ne!(left, Value::Null, "{taken}");
        assert_eq!(bench.call("stash.pop", left).await, done(false), "{taken}");
        assert_eq!(bench.text("README.md").unwrap(), "mine\n");
        assert_eq!(bench.text("new.txt").unwrap(), "new\n");
    }
}

/// Interrompe un'operazione mentre un hook come quello di <https://pre-commit.com> ha tolto di mezzo ciò che non è
/// in stage: lo rimetterebbe solo alla fine.
async fn interrupted(bench: &Bench, operation: &str, input: Value) {
    let script = "git diff --binary > ../patch && git checkout --quiet -- . \
        && touch ../started && sleep 20; git apply ../patch";
    bench.user_hook("pre-commit", script);
    let interrupt = async {
        bench.test.wait_for("started").await;
        assert_eq!(bench.text("other.txt").unwrap(), "first\n");
        bench.call("commit.interrupt", json!({})).await
    };
    let (outcome, _) = tokio::join!(bench.try_call(operation, input), interrupt);
    assert_eq!(outcome, Err(ErrorCode::ChangeInterrupted));
    assert_eq!(bench.text("other.txt").unwrap(), "an hour of work\n");
}

#[tokio::test]
async fn an_interrupted_commit_changes_nothing() {
    let test = TestRepository::with_commit();
    test.write("other.txt", "first\n");
    test.commit("Second");
    test.write("README.md", "ready\n");
    test.git(&["add", "README.md"]);
    test.write("other.txt", "an hour of work\n");
    let bench = Bench::new(test).await;
    let input = json!({ "message": "Slow", "files": [] });
    interrupted(&bench, "commit.create", input).await;
}

/// Lo stesso concludendo un'unione.
#[tokio::test]
async fn an_interrupted_merge_changes_nothing() {
    let test = with_conflict();
    test.write("other.txt", "first\n");
    test.commit("Other");
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    bench.test.write("other.txt", "an hour of work\n");
    interrupted(&bench, "paused.continue", json!({})).await;
}
