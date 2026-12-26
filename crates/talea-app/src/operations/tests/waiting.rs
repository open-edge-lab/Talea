//! Modifiche locali messe da parte: non vanno mai perse, qualunque cosa succeda prima che tornino.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, abandoned, conflicts, done, merge_topic as merge, side, with_conflict, with_two_stories,
};

/// Unione in pausa, con `README.md` messo da parte.
async fn paused_with_work_aside() -> Bench {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let outcome = bench.call("merge.start", merge("put_aside")).await;
    assert_eq!(outcome, conflicts());
    assert_eq!(bench.text("README.md").unwrap(), "first\n");
    bench
}

fn stashed(bench: &Bench, name: &str) -> String {
    bench.test.git(&["show", &format!("stash@{{0}}:{name}")])
}

/// Ciò che si scrive durante la pausa conta quanto ciò che si era messo da parte.
#[tokio::test]
async fn work_done_during_a_pause_is_kept_at_the_end() {
    let bench = paused_with_work_aside().await;
    bench.test.write("README.md", "written during the pause\n");
    bench.call("conflict.choose", side("ours")).await;

    assert_eq!(bench.call("paused.continue", json!({})).await, done(true));
    assert_eq!(
        bench.text("README.md").unwrap(),
        "written during the pause\n"
    );
    assert_eq!(stashed(&bench, "README.md"), "mine");
    // Annullando torna indietro solo l'unione.
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.subjects(), "Main, Second, First commit");
    assert_eq!(
        bench.text("README.md").unwrap(),
        "written during the pause\n"
    );
    assert_eq!(stashed(&bench, "README.md"), "mine");
}

#[tokio::test]
async fn work_on_another_file_is_kept_when_the_rest_stays_in_the_stash() {
    let test = with_conflict();
    test.write("shared.txt", "MINE\nb\nc\nd\ne\nf\ng\nh\n");
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("put_aside")).await;
    bench.test.write("README.md", "written during the pause\n");
    bench.call("conflict.choose", side("theirs")).await;

    assert_eq!(bench.call("paused.continue", json!({})).await, done(true));
    assert_eq!(
        bench.text("README.md").unwrap(),
        "written during the pause\n"
    );
    assert!(bench.text("shared.txt").unwrap().starts_with("TOPIC"));
    assert!(stashed(&bench, "shared.txt").starts_with("MINE"));
    bench.call("undo.last", json!({})).await;
    assert!(bench.text("shared.txt").unwrap().starts_with("MINE"));
    assert_eq!(
        bench.text("README.md").unwrap(),
        "written during the pause\n"
    );
    assert_eq!(bench.stashes(), 0);
}

#[tokio::test]
async fn work_done_during_a_pause_is_kept_when_it_is_abandoned() {
    for is_restarted in [false, true] {
        let mut bench = paused_with_work_aside().await;
        if is_restarted {
            bench = bench.restarted().await;
        }
        bench.test.write("README.md", "written during the pause\n");
        bench.test.write("new.txt", "new\n");
        assert_eq!(bench.call("paused.abort", json!({})).await, abandoned(true));
        assert_eq!(
            bench.text("README.md").unwrap(),
            "written during the pause\n"
        );
        assert_eq!(bench.text("new.txt").unwrap(), "new\n");
        assert_eq!(stashed(&bench, "README.md"), "mine");
    }
}

/// Se un file non si può riscrivere, le modifiche restano tutte nello stash e Talea lo dice.
#[cfg(windows)]
#[tokio::test]
async fn work_stays_in_the_stash_while_its_file_is_in_use() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    test.write("zzz.txt", "a new file\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.call("merge.start", merge("put_aside")).await;
    let held = bench.hold("README.md");
    assert_eq!(bench.call("paused.abort", json!({})).await, abandoned(true));
    drop(held);
    assert_eq!(bench.text("zzz.txt"), None, "half of the work came back");
    let left = bench.call("waiting.read", json!({})).await;
    assert_eq!(bench.call("stash.pop", left).await, done(false));
    assert_eq!(bench.picture(), before);
}

/// Lo stesso, quando l'operazione non riesce subito.
#[cfg(windows)]
#[tokio::test]
async fn a_failure_says_that_the_work_is_in_the_stash() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let script = "touch ../running; while [ ! -e ../held ]; do sleep 0.05; done; exit 1";
    bench.user_hook("pre-merge-commit", script);
    let holding = async {
        bench.test.wait_for("running").await;
        let held = bench.hold("README.md");
        std::fs::write(bench.test.parent().join("held"), "").unwrap();
        held
    };
    let merging = bench.try_call("merge.start", merge("put_aside"));
    let (outcome, held) = tokio::join!(merging, holding);
    assert_eq!(outcome, Err(ErrorCode::LocalChangesStashed));
    drop(held);
    assert_eq!(stashed(&bench, "README.md"), "mine");
    assert_eq!(bench.status().await["paused"], Value::Null);
}

/// L'operazione è riuscita, ma le modifiche non possono tornare: annullandola tornano.
#[cfg(windows)]
#[tokio::test]
async fn work_that_cannot_come_back_returns_with_undo() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.call("merge.start", merge("put_aside")).await;
    bench.call("conflict.choose", side("ours")).await;
    let held = bench.hold("README.md");
    assert_eq!(bench.call("paused.continue", json!({})).await, done(true));
    drop(held);
    assert_eq!(bench.text("new.txt"), None, "half of the work came back");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// L'operazione che le modifiche aspettavano può finire altrove: Talea le propone ancora.
#[tokio::test]
async fn work_left_behind_is_offered_again() {
    let bench = paused_with_work_aside().await;
    assert_eq!(bench.call("waiting.read", json!({})).await, Value::Null);
    bench.terminal(&["merge", "--abort"]);
    let left = bench.call("waiting.read", json!({})).await;
    assert_eq!(left["stash"], bench.test.git(&["rev-parse", "stash@{0}"]));
    // Lo si può rifiutare: lo stash resta.
    bench.call("waiting.forget", left.clone()).await;
    assert_eq!(bench.call("waiting.read", json!({})).await, Value::Null);
    assert_eq!(bench.stashes(), 1);
    assert_eq!(bench.call("stash.pop", left).await, done(false));
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
}

/// Un appunto rimasto da un'altra volta non sovrascrive ciò che nel frattempo è cambiato.
#[tokio::test]
async fn an_old_note_does_not_overwrite_newer_work() {
    let bench = paused_with_work_aside().await;
    bench.terminal(&["merge", "--abort"]);
    let left = bench.call("waiting.read", json!({})).await;
    bench.call("stash.apply", left).await;
    bench
        .test
        .write("README.md", "mine, and an hour of work more\n");
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    bench.call("paused.continue", json!({})).await;
    let content = bench.text("README.md").unwrap();
    assert_eq!(content, "mine, and an hour of work more\n");
    bench.call("undo.last", json!({})).await;
    let content = bench.text("README.md").unwrap();
    assert_eq!(content, "mine, and an hour of work more\n");
}

/// Modifiche di ogni genere: rinominati, eliminati, in stage e cambiati ancora.
fn with_every_change() -> TestRepository {
    let test = with_conflict();
    for name in ["renamed.txt", "gone-staged.txt", "gone.txt", "both.txt"] {
        test.write(name, &format!("{name}\nof\nmany\nlines\n"));
    }
    test.commit("Files to change");
    test.git(&["mv", "renamed.txt", "new-name.txt"]);
    test.git(&["rm", "--quiet", "gone-staged.txt"]);
    std::fs::remove_file(test.work_tree().join("gone.txt")).unwrap();
    test.write("both.txt", "staged\n");
    test.git(&["add", "both.txt"]);
    test.write("both.txt", "staged and changed\r\n");
    test.write("folder/però 1.txt", "new\n");
    test.write("staged-new.txt", "staged new\n");
    test.git(&["add", "staged-new.txt"]);
    test.write("staged-new.txt", "staged new and changed\n");
    test
}

#[tokio::test]
async fn every_kind_of_change_comes_back() {
    for (end, is_restarted) in [
        ("paused.abort", false),
        ("paused.abort", true),
        ("paused.continue", false),
    ] {
        let mut bench = Bench::new(with_every_change()).await;
        let before = bench.picture();
        bench.call("merge.start", merge("put_aside")).await;
        if is_restarted {
            bench = bench.restarted().await;
        }
        bench.call("conflict.choose", side("theirs")).await;
        bench.call(end, json!({})).await;
        if end == "paused.continue" {
            bench.call("undo.last", json!({})).await;
        }
        assert_eq!(bench.picture(), before, "{end}, restarted: {is_restarted}");
    }
}
