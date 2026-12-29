//! Ciò che l'utente scrive mentre Talea torna indietro, o mentre lavorava l'operazione da annullare.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, done, merge_topic as merge, side, with_two_stories};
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
async fn work_after_a_discard(
    operation: &str,
    input: impl FnOnce(&TestRepository) -> Value,
    expected: Value,
) {
    let test = with_two_stories();
    test.write("README.md", "older work\n");
    let input = input(&test);
    let bench = Bench::new(test).await;
    // Con un file solo `git restore` avvia comunque l'hook, alla fine.
    bench.user_hook("post-checkout", WAIT);
    let outcome = call_and_act(&bench, operation, input, || {
        bench.test.write("README.md", WRITTEN);
    });
    assert_eq!(outcome.await, Ok(expected));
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
    work_after_a_discard("discard.files", input, Value::Null).await;
}

#[tokio::test]
async fn undoing_a_hard_reset_does_not_cover_newer_work() {
    let input = |test: &TestRepository| json!({ "commit": test.git(&["rev-parse", "HEAD~1"]) });
    let expected = json!({ "keptInTrash": [] });
    work_after_a_discard("branch.reset_hard", input, expected).await;
}

/// Tenute tutte le mie versioni, nell'unione non resta nulla in stage. Ciò che ci finisce mentre l'hook lavora è mio.
#[tokio::test]
async fn an_empty_merge_that_took_a_file_of_mine_cannot_be_undone() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    bench.user_hook("pre-commit", WAIT);
    let concluded = call_and_act(&bench, "paused.continue", json!({}), || {
        bench.test.write("mine.txt", WRITTEN);
        bench.terminal(&["add", "mine.txt"]);
    });
    assert_eq!(concluded.await, Ok(done(false)));
    assert_eq!(bench.next_undo().await, Value::Null);
}
