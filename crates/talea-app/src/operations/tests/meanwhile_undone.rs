//! Ciò che l'utente scrive mentre Talea torna indietro, o mentre lavorava l'operazione da annullare.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, done, merge_topic as merge, with_two_stories};
use super::meanwhile::{WAIT, WRITTEN, call_and_act};
use super::waiting::stashed;

/// `README.md` era stato messo da parte, e l'utente lo salva ancora mentre il branch torna indietro.
#[tokio::test]
async fn an_undo_does_not_cover_what_is_being_written() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let outcome = bench.call("merge.start", merge("put_aside")).await;
    assert_eq!(outcome, done(false));
    let after = bench.test.git(&["rev-parse", "HEAD"]);
    bench.user_hook("post-checkout", WAIT);
    let undone = call_and_act(&bench, "undo.last", json!({}), || {
        bench.test.write("README.md", WRITTEN);
    });
    assert_eq!(undone.await, Err(ErrorCode::LocalChangesStashed));
    assert_eq!(bench.text("README.md").as_deref(), Some(WRITTEN));
    assert_eq!(stashed(&bench, "README.md"), "mine");
    assert_eq!(bench.test.git(&["rev-parse", "HEAD"]), after);
}

/// Dopo uno scarto l'utente ha già ricominciato a scrivere: si torna indietro solo se rinuncia a quello.
async fn work_after_a_discard(operation: &str, input: impl FnOnce(&TestRepository) -> Value) {
    let test = with_two_stories();
    test.write("README.md", "older work\n");
    let input = input(&test);
    let bench = Bench::new(test).await;
    // Con un file solo `git restore` avvia comunque l'hook, alla fine.
    bench.user_hook("post-checkout", WAIT);
    let outcome = call_and_act(&bench, operation, input, || {
        bench.test.write("README.md", WRITTEN);
    });
    assert_eq!(outcome.await, Ok(Value::Null));
    assert_eq!(bench.text("README.md").as_deref(), Some(WRITTEN));
    let refused = bench.try_call("undo.last", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::UndoNotPossible));
    assert_eq!(bench.text("README.md").as_deref(), Some(WRITTEN));
    bench.terminal(&["restore", "README.md"]);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("README.md").as_deref(), Some("older work\n"));
}

#[tokio::test]
async fn undoing_a_discard_does_not_cover_newer_work() {
    let input = |_: &TestRepository| json!({ "files": ["README.md"] });
    work_after_a_discard("discard.files", input).await;
}

#[tokio::test]
async fn undoing_a_hard_reset_does_not_cover_newer_work() {
    let input = |test: &TestRepository| json!({ "commit": test.git(&["rev-parse", "HEAD~1"]) });
    work_after_a_discard("branch.reset_hard", input).await;
}
