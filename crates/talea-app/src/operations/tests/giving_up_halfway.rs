//! Talea si chiude mentre abbandona un'operazione, o l'utente se ne va dal terminale senza abbandonarla: ciò che ne
//! resta non si deve poter concludere.

use serde_json::json;
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};

use super::bench::{Bench, abandoned, conflicts, rebase_topic as rebase, side, with_conflict};
use super::giving_up::with_more_arrivals;

/// Si chiude un attimo prima di un comando: l'ultimo con quel nome fra quelli con cui si abbandona, o uno dei
/// precedenti.
async fn closed_before(command: &str, earlier: usize, paused: impl AsyncFn() -> Bench) -> Bench {
    let count = Faults::default();
    let bench = paused().await;
    let whole = count.during(bench.try_call("paused.abort", json!({})));
    assert_eq!(whole.await, Some(Ok(abandoned(false))));
    let steps = count.reached(Step::Changing);
    let last = steps.iter().rposition(|step| *step == command).unwrap();

    let bench = paused().await;
    let closing = Faults::at(Step::Changing, last - earlier, Fault::Close);
    let closed = closing.during(bench.try_call("paused.abort", json!({})));
    assert_eq!(closed.await, None);
    bench.restarted().await
}

/// Un attimo prima di tornare al branch. Tenendo di nuovo la mia versione del conflitto il commit non è più vuoto, ma
/// gli manca il resto.
#[tokio::test]
async fn a_rebase_that_was_half_given_up_cannot_go_on() {
    let paused = async || {
        let test = with_more_arrivals();
        test.git(&["switch", "--quiet", "topic"]);
        let bench = Bench::new(test).await;
        let onto = json!({ "kind": "local", "name": "main" });
        let input = json!({ "onto": onto, "localChanges": "keep" });
        assert_eq!(bench.call("rebase.start", input).await, conflicts());
        bench
    };
    let bench = closed_before("checkout", 0, paused).await;
    bench.call("conflict.choose", side("theirs")).await;
    let refused = bench.try_call("paused.continue", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::OperationHalfAbandoned));
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.text("feature.txt").as_deref(), Some("feature\n"));
}

/// I file sono già riscritti e lo stage no. Anche il secondo tentativo si ferma: ciò che manca non è tornato, e
/// l'unione non si può ancora concludere.
#[cfg(windows)]
#[tokio::test]
async fn a_second_attempt_that_fails_does_not_make_the_merge_whole() {
    let paused = async || {
        let bench = Bench::new(with_more_arrivals()).await;
        let merge = super::bench::merge_topic("keep");
        bench.call("merge.start", merge).await;
        bench
    };
    // Il comando prima è quello con cui cambia lo stage.
    let bench = closed_before("merge", 1, paused).await;
    let held = bench.hold("shared.txt");
    let refused = bench.try_call("paused.abort", json!({})).await;
    assert!(refused.is_err(), "{refused:?}");
    drop(held);
    bench.call("conflict.choose", side("ours")).await;
    bench.terminal(&["add", "--all"]);
    let refused = bench.try_call("paused.continue", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::OperationHalfAbandoned));
}

/// L'utente è tornato a mano su un altro branch, e per git il rebase è ancora in pausa. Continuando, i commit
/// finirebbero lì, insieme a ciò che ha in stage.
#[tokio::test]
async fn a_rebase_left_from_the_terminal_does_not_go_on_elsewhere() {
    for backend in ["merge", "apply"] {
        let test = with_conflict();
        test.write("last.txt", "last\n");
        test.commit("Last");
        test.git(&["config", "rebase.backend", backend]);
        let bench = Bench::new(test).await;
        assert_eq!(
            bench.call("rebase.start", rebase("keep")).await,
            conflicts()
        );
        bench.test.git(&["reset", "--quiet", "--hard"]);
        bench
            .test
            .git(&["checkout", "--quiet", "-b", "other", "topic"]);
        bench.test.write("work.txt", "work\n");
        bench.test.git(&["add", "work.txt"]);
        let branches = || {
            let format = "--format=%(refname) %(objectname)";
            bench.test.git(&["for-each-ref", format, "refs/heads"])
        };
        let before = branches();
        let outcome = bench.call("paused.continue", json!({})).await;
        assert_eq!(outcome, json!({ "kind": "unchanged" }), "{backend}");
        assert_eq!(branches(), before, "{backend}");
        assert_eq!(bench.test.git(&["status", "--porcelain"]), "A  work.txt");
    }
}
