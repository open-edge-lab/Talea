//! File tenuti aperti da un altro programma. Solo su Windows impediscono di sostituirli o di eliminarli.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::abandoning::every_operation;
use super::bench::{
    Bench, abandoned, done, merge_topic as merge, rebase_topic as rebase, side, with_conflict,
    with_topic, with_two_stories,
};
use super::waiting::stashed;

/// Su Windows git cambia branch anche se non riesce a sostituire un file, e risponde che va tutto bene.
#[tokio::test]
async fn a_file_in_use_does_not_leave_a_switch_half_done() {
    let test = with_topic();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let held = bench.hold("shared.txt");
    for local_changes in ["keep", "put_aside"] {
        let input = json!({ "name": "topic", "localChanges": local_changes });
        let refused = bench.try_call("branch.switch", input).await;
        assert_eq!(refused, Err(ErrorCode::FileNotWritable), "{local_changes}");
        assert_eq!(bench.picture(), before, "{local_changes}");
        assert_eq!(bench.test.git(&["stash", "list"]), "");
    }
    drop(held);
    let input = json!({ "name": "topic", "localChanges": "keep" });
    assert_eq!(bench.call("branch.switch", input).await, done(false));
}

/// Su Windows un file aperto in un altro programma non si può sostituire: git si ferma dopo averne già
/// riscritti altri.
#[tokio::test]
async fn a_file_in_use_leaves_everything_as_it_was() {
    let test = TestRepository::with_commit();
    for name in ["a.txt", "z.txt"] {
        test.write(name, "first\n");
    }
    test.commit("Second");
    for name in ["README.md", "a.txt", "new.txt", "z.txt"] {
        test.write(name, "changed\n");
    }
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let held = bench.hold("README.md");

    let files = json!({ "files": ["README.md", "a.txt", "new.txt", "z.txt"] });
    for (operation, input) in [("discard.files", files), ("discard.all", json!({}))] {
        let refused = bench.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::FileNotWritable), "{operation}");
        assert_eq!(bench.picture(), before, "{operation}");
        assert_eq!(bench.next_undo().await, Value::Null);
    }
    drop(held);
    bench.call("discard.all", json!({})).await;
}

/// Un file tenuto chiuso a chiave da un altro programma, come Word o un antivirus, è un ostacolo di un
/// momento.
#[tokio::test]
async fn an_undo_can_be_tried_again() {
    use std::os::windows::fs::OpenOptionsExt;

    let test = TestRepository::with_commit();
    test.write("README.md", "mine\n");
    test.write("other.txt", "other\n");
    let bench = Bench::new(test).await;
    for name in ["other.txt", "README.md"] {
        bench
            .call("discard.files", json!({ "files": [name] }))
            .await;
    }
    let mut options = std::fs::File::options();
    let options = options.read(true).write(true).share_mode(0);
    let locked = options
        .open(bench.test.work_tree().join("README.md"))
        .unwrap();
    bench.try_call("undo.last", json!({})).await.unwrap_err();
    drop(locked);
    for (name, content) in [("README.md", "mine\n"), ("other.txt", "other\n")] {
        assert_eq!(bench.next_undo().await, "discard");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.text(name).unwrap(), content);
    }
}

/// Se un file non si può riscrivere, le modifiche restano tutte nello stash e Talea lo dice.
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

/// Un file aperto in un altro programma: si può riprovare, e alla fine non manca nulla.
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
        let paused = bench.picture();
        let file = bench.hold(held);
        let first = bench.try_call("paused.abort", json!({})).await;
        drop(file);
        if bench.status().await["paused"] != Value::Null {
            assert_eq!(bench.stashes(), 1, "{operation}: {first:?}");
            // Git può averne già tolti alcuni: concludendo l'operazione mancherebbero.
            assert_eq!(bench.picture(), paused, "{operation}, {held}");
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

/// Un file del commit successivo è aperto in un altro programma. Chiuso quello, si continua.
#[tokio::test]
async fn a_rebase_stopped_by_a_file_in_use_goes_on() {
    let test = with_conflict();
    test.write("later.txt", "later\n");
    test.write("README.md", "changed by the second commit\n");
    test.commit("Second of main");
    test.write("last.txt", "last\n");
    test.commit("Third of main");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.call("rebase.start", rebase("keep")).await;
    bench.call("conflict.choose", side("theirs")).await;
    let held = bench.hold("README.md");
    let refused = bench.try_call("paused.continue", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::FileNotWritable));
    drop(held);
    assert_eq!(bench.status().await["untracked"], json!([]));
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    let expected = "Third of main, Second of main, Main, Topic, Second, First commit";
    assert_eq!(bench.subjects(), expected);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Saltato un commit, git non riesce ad applicare quello dopo: ciò che ne aveva già scritto non è dell'utente.
#[tokio::test]
async fn a_commit_that_fails_after_a_skipped_one() {
    for is_rebase in [true, false] {
        let test = TestRepository::with_commit();
        test.write("both.txt", "1\n2\n3\n4\n5\n6\n7\n");
        for name in ["again.txt", "held.txt", "shared.txt"] {
            test.write(name, "old\n");
        }
        test.commit("Files");
        test.git(&["switch", "--quiet", "--create", "topic"]);
        test.write("shared.txt", "theirs\n");
        test.commit("Topic");
        test.git(&["switch", "--quiet", "main"]);
        test.write("shared.txt", "ours\n");
        test.write("both.txt", "ONE\n2\n3\n4\n5\n6\n7\n");
        test.commit("First of two");
        test.write("both.txt", "ONE\n2\n3\n4\n5\n6\nSEVEN\n");
        for name in ["again.txt", "held.txt", "new.txt"] {
            test.write(name, "second\n");
        }
        test.commit("Second of two");
        if !is_rebase {
            test.git(&["switch", "--quiet", "topic"]);
        }
        let bench = Bench::new(test).await;
        if is_rebase {
            bench.call("rebase.start", rebase("keep")).await;
        } else {
            bench.terminal(&["cherry-pick", "main~1", "main"]);
            bench.test.write("README.md", "mine\n");
            bench.terminal(&["add", "README.md"]);
        }
        let held = bench.hold("held.txt");
        let refused = bench.try_call("paused.skip", json!({})).await;
        drop(held);
        assert_eq!(refused, Err(ErrorCode::FileNotWritable));
        let left = bench.test.git(&["status", "--porcelain"]);
        assert_eq!(left, if is_rebase { "" } else { " M README.md" });
        assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
        assert_eq!(
            bench.subjects(),
            "Second of two, Topic, Files, First commit"
        );
        let both = bench.text("both.txt");
        assert_eq!(both.as_deref(), Some("1\n2\n3\n4\n5\n6\nSEVEN\n"));
    }
}

/// Con `rebase.updateRefs` si spostano più branch insieme: se non riesce tornano tutti.
#[tokio::test]
async fn every_branch_goes_back_when_a_rebase_fails() {
    let test = TestRepository::with_commit();
    test.write("old.txt", "old\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\n");
    test.commit("Main");
    test.git(&["branch", "middle"]);
    test.git(&["rm", "--quiet", "old.txt"]);
    test.git(&["commit", "--quiet", "--message", "Drop"]);
    test.git(&["config", "rebase.updateRefs", "true"]);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let script = "touch ../running; while [ ! -e ../held ]; do sleep 0.05; done; exit 0";
    bench.user_hook("post-checkout", script);
    let holding = async {
        bench.test.wait_for("running").await;
        let held = bench.hold("old.txt");
        std::fs::write(bench.test.parent().join("held"), "").unwrap();
        held
    };
    let rebasing = bench.try_call("rebase.start", rebase("keep"));
    let (refused, held) = tokio::join!(rebasing, holding);
    drop(held);
    assert_eq!(refused, Err(ErrorCode::FileNotWritable));
    // Finché era aperto non si poteva eliminare: resta come un file nuovo.
    std::fs::remove_file(bench.test.work_tree().join("old.txt")).unwrap();
    assert_eq!(bench.picture(), before);
}
