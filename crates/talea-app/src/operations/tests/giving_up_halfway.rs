//! Talea si chiude mentre abbandona un'operazione: ciò che ne resta non si deve poter concludere.

use serde_json::json;
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};

use super::bench::{Bench, abandoned, conflicts, side};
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
