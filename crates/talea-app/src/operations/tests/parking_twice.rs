//! Più modifiche da parte nello stesso momento: non si confondono.

use serde_json::{Value, json};

use super::bench::{
    Bench, abandoned, conflicts, done, merge_topic as merge, rebase_topic as rebase, side,
    with_conflict,
};
use super::waiting::stashed;

/// Delle modifiche rimaste indietro si propongono finché l'utente non decide, anche se intanto lavora.
#[tokio::test]
async fn work_left_behind_is_offered_after_other_operations() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("put_aside")).await;
    bench.terminal(&["merge", "--abort"]);
    let left = bench.call("waiting.read", json!({})).await;
    assert_ne!(left, Value::Null);
    bench.test.write("new.txt", "new\n");
    let head = bench.test.git(&["rev-parse", "HEAD~1"]);
    let input = json!({ "commit": head, "localChanges": "put_aside" });
    assert_eq!(bench.call("head.detach", input).await, done(false));
    assert_eq!(bench.stashes(), 1);
    assert_eq!(
        bench.call("waiting.read", json!({})).await,
        left,
        "nobody mentions the first changes any more"
    );
}

/// Due pause di fila, con del lavoro da parte ogni volta.
#[tokio::test]
async fn two_pauses_in_a_row_keep_them_apart() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    test.write("new.txt", "new\n");
    let topic = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let copy = json!({ "commit": topic, "localChanges": "put_aside" });
    for (name, input) in [
        ("merge.start", merge("put_aside")),
        ("commit.cherry_pick", copy),
        ("rebase.start", rebase("put_aside")),
    ] {
        assert_eq!(bench.call(name, input).await, conflicts());
        bench.call("conflict.choose", side("theirs")).await;
        assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
        assert_eq!(bench.text("README.md").unwrap(), "mine\n");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.picture(), before, "{name}");
    }
}

/// Abbandonare e ricominciare, con del lavoro messo da parte e altro lavoro durante la pausa.
#[tokio::test]
async fn work_of_two_moments_is_all_there() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("put_aside")).await;
    // Durante la pausa, su due file: uno è già da parte, l'altro no.
    bench.test.write("README.md", "written during the pause\n");
    bench.test.write("notes.txt", "notes\n");
    let outcome = bench.call("paused.abort", json!({})).await;
    // Quelle di prima tornano, le ultime non ci stanno più.
    assert_eq!(outcome, abandoned(true));
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
    assert_eq!(stashed(&bench, "README.md"), "written during the pause");
    assert_eq!(bench.stashes(), 1);
}

/// Un'unione si ferma, l'utente la conclude dal terminale, ne comincia un'altra dal terminale: il
/// lavoro da parte non va confuso.
#[tokio::test]
async fn another_pause_does_not_take_the_work_of_the_first() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let topic = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    assert_eq!(
        bench.call("merge.start", merge("put_aside")).await,
        conflicts()
    );
    bench.terminal(&["merge", "--abort"]);
    bench.terminal(&["cherry-pick", &topic]);
    let left = bench.call("waiting.read", json!({})).await;
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    let again = bench.call("waiting.read", json!({})).await;
    assert_eq!(again, left);
    assert_eq!(bench.call("stash.pop", again).await, done(false));
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
}

/// Un rebase cominciato dal terminale con `rebase.autoStash`: le modifiche le ha messe da parte git.
#[tokio::test]
async fn changes_put_aside_by_git_come_back() {
    let test = with_conflict();
    test.git(&["config", "rebase.autoStash", "true"]);
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.terminal(&["rebase", "topic"]);
    assert_eq!(bench.text("README.md").unwrap(), "first\n");
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned(false));
    assert_eq!(bench.picture(), before);
}

/// Modifiche rimaste indietro, riprese con un conflitto e poi risolte: non vanno più proposte.
#[tokio::test]
async fn work_taken_back_is_not_offered_again() {
    let test = with_conflict();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("put_aside")).await;
    bench.terminal(&["merge", "--abort"]);
    bench
        .test
        .write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nOTHER\n");
    bench.test.commit("Other");
    let left = bench.call("waiting.read", json!({})).await;
    assert_ne!(left, Value::Null);
    assert_eq!(bench.call("stash.pop", left).await, conflicts());
    bench
        .test
        .write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nOTHER and MINE\n");
    bench
        .call("conflict.resolve", json!({ "path": "shared.txt" }))
        .await;
    let input = json!({ "message": "Both", "files": [] });
    bench.call("commit.create", input).await;
    let again = bench.call("waiting.read", json!({})).await;
    assert_eq!(
        again,
        Value::Null,
        "Talea says that the changes are not back"
    );
}
