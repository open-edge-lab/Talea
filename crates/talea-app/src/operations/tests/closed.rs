//! Talea che si chiude nel mezzo di una modifica: riaprendola, il lavoro locale c'è ancora.

use std::time::Duration;

use serde_json::{Value, json};
use talea_testkit::TestRepository;
use tokio::runtime::Runtime;

use super::bench::{
    Bench, abandoned, done, merge_topic as merge, rebase_topic as rebase, with_two_stories,
};

/// Chiude Talea appena parte un hook dell'operazione, che git porta comunque a termine.
fn closed_during(
    test: TestRepository,
    hook: &str,
    prepare: &[(&str, Value)],
    operation: &str,
    input: Value,
) -> TestRepository {
    let runtime = Runtime::new().unwrap();
    let bench = runtime.block_on(async {
        let bench = Bench::new(test).await;
        for (operation, input) in prepare {
            bench.call(operation, input.clone()).await;
        }
        bench.user_hook(
            hook,
            "touch ../running; sleep 0.5; touch ../finished; exit 0",
        );
        tokio::select! {
            outcome = bench.try_call(operation, input) => panic!("too fast: {outcome:?}"),
            () = bench.test.wait_for("running") => {}
        }
        bench
    });
    runtime.shutdown_background();
    let test = bench.test;
    Runtime::new().unwrap().block_on(async {
        test.wait_for("finished").await;
        // Git ha ancora qualcosa da scrivere dopo l'hook.
        tokio::time::sleep(Duration::from_secs(1)).await;
    });
    test
}

fn work_in_progress() -> TestRepository {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    test.write("new.txt", "new\n");
    test
}

/// Le modifiche sono nello stash, e Talea propone di riprenderle.
///
/// Fuori da Windows git può fermarsi alla prima riga che scrive, perché nessuno la legge più. Allora tornano
/// quando si abbandona l'operazione rimasta in pausa.
fn assert_work_is_offered(test: TestRepository) {
    Runtime::new().unwrap().block_on(async {
        let bench = Bench::new(test).await;
        assert_eq!(bench.text("new.txt"), None);
        let left = bench.call("waiting.read", json!({})).await;
        if cfg!(unix) && bench.status().await["paused"] != Value::Null {
            assert_eq!(left, Value::Null);
            let outcome = bench.call("paused.abort", json!({})).await;
            assert_eq!(outcome, abandoned(false));
        } else {
            assert_eq!(bench.call("stash.pop", left).await, done(false));
        }
        assert_eq!(bench.text("README.md").unwrap(), "mine\n");
        assert_eq!(bench.text("new.txt").unwrap(), "new\n");
        assert_eq!(bench.call("waiting.read", json!({})).await, Value::Null);
    });
}

#[test]
fn work_put_aside_for_a_rebase_is_offered_again() {
    let test = work_in_progress();
    let test = closed_during(test, "pre-rebase", &[], "rebase.start", rebase("put_aside"));
    assert_work_is_offered(test);
}

#[test]
fn work_is_not_lost_while_undoing() {
    let test = work_in_progress();
    let prepare = [("merge.start", merge("put_aside"))];
    let test = closed_during(test, "post-checkout", &prepare, "undo.last", json!({}));
    assert_work_is_offered(test);
}

/// Chiudendola come si deve, Talea aspetta la modifica in corso e non resta nulla da riprendere.
#[tokio::test]
async fn a_change_is_finished_before_closing() {
    let bench = Bench::new(work_in_progress()).await;
    bench.user_hook("post-checkout", "touch ../running; sleep 0.5; exit 0");
    let input = json!({ "name": "topic", "localChanges": "put_aside" });
    tokio::select! {
        outcome = bench.try_call("branch.switch", input) => panic!("too fast: {outcome:?}"),
        () = bench.test.wait_for("running") => {}
    }
    bench.close().await;
    assert_eq!(bench.test.git(&["branch", "--show-current"]), "topic");
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
    assert_eq!(bench.text("new.txt").unwrap(), "new\n");
    assert_eq!(bench.stashes(), 0);
}
