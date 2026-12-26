//! Modifiche fatte durante una pausa: non vanno perse, e non finiscono nel commit di qualcun altro.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::abandoning::every_operation;
use super::bench::{
    Bench, abandoned, blocked, conflicts, done, merge_topic as merge, rebase_topic as rebase, side,
    with_conflict, with_topic,
};
use super::waiting::stashed;

const HOUR: &str = "one\ntwo\nthree\nan hour of work\n";

/// Durante la pausa si lavora su un file che esiste solo nel branch corrente, e lo si mette in stage.
async fn staged_work_on_own_file(index: usize, end: &str, expected: Value) {
    let test = with_own_file();
    let (name, mut input) = every_operation(&test)[index].clone();
    input["localChanges"] = json!("keep");
    let bench = Bench::new(test).await;
    assert_eq!(bench.call(name, input).await, conflicts());
    bench.test.write("main-only.txt", HOUR);
    let files = json!({ "files": ["main-only.txt"] });
    bench.call("stage.files", files).await;
    assert_eq!(bench.call(end, json!({})).await, expected);
    assert_eq!(bench.text("main-only.txt").as_deref(), Some(HOUR));
}

/// In un rebase con altri commit in attesa, il commit in corso ha portato anche un file senza conflitti.
fn with_more_commits() -> TestRepository {
    let test = with_topic();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("README.md", "first\nadded by the first commit\n");
    test.write("new-of-main.txt", "new\n");
    test.commit("One");
    test.write("other.txt", "other\n");
    test.commit("Two");
    test
}

/// `main` ha anche un file che `topic` non ha mai avuto.
fn with_own_file() -> TestRepository {
    let test = with_topic();
    test.write("main-only.txt", "one\ntwo\nthree\n");
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Main");
    test
}

#[tokio::test]
async fn abandoning_a_merge_keeps_them() {
    staged_work_on_own_file(0, "paused.abort", abandoned(false)).await;
}

#[tokio::test]
async fn abandoning_a_copy_keeps_them() {
    staged_work_on_own_file(2, "paused.abort", abandoned(false)).await;
}

#[tokio::test]
async fn skipping_a_copy_keeps_them() {
    staged_work_on_own_file(2, "paused.skip", json!({ "kind": "unchanged" })).await;
}

/// In un rebase il file esiste solo nel branch su cui si riparte: le modifiche restano in uno stash.
#[tokio::test]
async fn abandoning_a_rebase_keeps_them() {
    let test = with_conflict();
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.test.write("topic.txt", "topic\nan hour of work\n");
    let files = json!({ "files": ["topic.txt"] });
    bench.call("stage.files", files).await;
    assert_eq!(bench.call("paused.abort", json!({})).await, abandoned(true));
    assert_eq!(stashed(&bench, "topic.txt"), "topic\nan hour of work");
}

#[tokio::test]
async fn a_rebase_can_skip_among_more_commits() {
    let bench = Bench::new(with_more_commits()).await;
    assert_eq!(
        bench.call("rebase.start", rebase("keep")).await,
        conflicts()
    );
    // L'utente non ha toccato nulla.
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
}

/// Il commit in corso aggiunge una riga che un commit successivo toglie: abbandonando non deve ricomparire.
#[tokio::test]
async fn abandoning_a_rebase_does_not_invent_changes() {
    let test = with_topic();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("README.md", "first\ndebug line\n");
    test.commit("One");
    test.write("other.txt", "other\n");
    test.commit("Two");
    test.write("README.md", "first\n");
    test.commit("Remove the debug line");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.call("rebase.start", rebase("keep")).await;
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.picture(), before);
    assert_eq!(outcome, abandoned(false));
}

/// Lo stesso, ma le versioni sono in conflitto: l'utente legge che delle sue modifiche sono in uno stash.
#[tokio::test]
async fn abandoning_a_rebase_does_not_invent_a_stash() {
    let test = with_topic();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("README.md", "version one\n");
    test.commit("One");
    test.write("other.txt", "other\n");
    test.commit("Two");
    test.write("README.md", "version three\n");
    test.commit("Three");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.call("rebase.start", rebase("keep")).await;
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned(false));
    assert_eq!(bench.stashes(), 0);
    assert_eq!(bench.picture(), before);
}

/// Un file portato dal commit in corso, tolto dallo stage: il commit non deve perderlo in silenzio.
#[tokio::test]
async fn nothing_is_left_out_of_a_rebased_commit() {
    let bench = Bench::new(with_more_commits()).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.call("conflict.choose", side("theirs")).await;
    bench
        .call("unstage.files", json!({ "files": ["new-of-main.txt"] }))
        .await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, blocked(&["new-of-main.txt"]));
}

/// Un file nuovo dell'utente non c'entra con ciò che si copia, ma nell'altro branch ne esiste uno con lo
/// stesso nome.
#[tokio::test]
async fn an_unrelated_file_does_not_stop_a_copy() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("config.json", "of topic\n");
    test.commit("Config of topic");
    test.write("shared.txt", "TOPIC\nb\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    test.write("config.json", "mine\n");
    let topic = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    let copy = json!({ "commit": topic, "localChanges": "keep" });
    assert_eq!(bench.call("commit.cherry_pick", copy).await, conflicts());
    bench.call("conflict.choose", side("theirs")).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.text("config.json").as_deref(), Some("mine\n"));
}

/// Lo stesso con un'unione: `main` ha smesso di registrare il file, e l'utente ne tiene uno suo.
#[tokio::test]
async fn an_unrelated_file_does_not_stop_a_merge() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.write("config.json", "example\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.git(&["rm", "--quiet", "config.json"]);
    test.commit("Main");
    test.write("config.json", "mine\n");
    let bench = Bench::new(test).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    bench.call("conflict.choose", side("theirs")).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.text("config.json").as_deref(), Some("mine\n"));
}

/// L'unione elimina un file; l'utente toglie l'eliminazione dallo stage. Il commit non elimina più.
#[tokio::test]
async fn a_deletion_is_not_left_out_of_a_merge() {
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
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("theirs")).await;
    bench
        .call("unstage.files", json!({ "files": ["old.txt"] }))
        .await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, blocked(&["old.txt"]));
}

/// Patch in pausa: ciò che l'utente ha messo in stage nel frattempo.
#[tokio::test]
async fn abandoning_patches_keeps_them() {
    let bench = Bench::new(with_own_file()).await;
    let patches = [
        "format-patch",
        "--quiet",
        "-1",
        "topic",
        "--output=../patch",
    ];
    bench.terminal(&patches);
    bench.terminal(&["am", "--3way", "../patch"]);
    bench.test.write("README.md", "first\nan hour of work\n");
    bench
        .call("stage.files", json!({ "files": ["README.md"] }))
        .await;
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    assert_eq!(bench.text("README.md").unwrap(), "first\nan hour of work\n");
}

/// Un file nuovo dell'utente, che nell'altro branch esiste già.
#[tokio::test]
async fn a_new_file_that_the_other_branch_knows_stays() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("notes.txt", "notes of topic\n");
    test.commit("Notes");
    test.write("shared.txt", "TOPIC\nb\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    let topic = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    let copy = json!({ "commit": topic, "localChanges": "keep" });
    assert_eq!(bench.call("commit.cherry_pick", copy).await, conflicts());
    bench.test.write("notes.txt", "my notes\n");
    bench
        .call("stage.files", json!({ "files": ["notes.txt"] }))
        .await;
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    assert_eq!(bench.text("notes.txt").as_deref(), Some("my notes\n"));
}

/// Risolto tutto, si toglie per sbaglio un file dallo stage: il commit non deve perderlo.
#[tokio::test]
async fn a_modified_file_is_not_left_out_of_a_copy() {
    let test = with_topic();
    test.git(&["switch", "--quiet", "topic"]);
    test.write("README.md", "first\nof topic\n");
    test.write("shared.txt", "TOPIC AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Again");
    let topic = test.git(&["rev-parse", "topic"]);
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    let copy = json!({ "commit": topic, "localChanges": "keep" });
    assert_eq!(bench.call("commit.cherry_pick", copy).await, conflicts());
    bench.call("conflict.choose", side("theirs")).await;
    bench
        .call("unstage.files", json!({ "files": ["README.md"] }))
        .await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, blocked(&["README.md"]));
}
