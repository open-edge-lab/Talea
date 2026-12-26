//! Operazioni in pausa che vanno avanti, anche quando qualcosa si mette di traverso.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, blocked, conflicts, done, merge_topic as merge, rebase_topic as rebase, side,
    with_conflict, with_topic, with_two_stories,
};

const LINT: &str = "echo 'lint: src/index.ts is now empty, nothing to commit' >&2; exit 1";

/// Un hook può scrivere le stesse parole di git: il lavoro sui conflitti non va buttato per questo.
#[tokio::test]
async fn words_of_a_hook_do_not_skip_a_commit() {
    let test = with_conflict();
    let topic = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    let copy = json!({ "commit": topic, "localChanges": "keep" });
    for (operation, input) in [("commit.cherry_pick", copy), ("merge.start", merge("keep"))] {
        bench.user_hook("pre-commit", "exit 0");
        assert_eq!(bench.call(operation, input).await, conflicts());
        bench.test.write("shared.txt", "resolved by hand\n");
        bench
            .call("conflict.resolve", json!({ "path": "shared.txt" }))
            .await;
        bench.user_hook("pre-commit", LINT);
        let outcome = bench.call("paused.continue", json!({})).await;
        assert_eq!(outcome["kind"], "refused", "{operation}");
        assert_eq!(bench.text("shared.txt").unwrap(), "resolved by hand\n");
        bench.call("paused.abort", json!({})).await;
    }
}

/// E un hook che riesce può parlare di file: l'operazione è comunque riuscita.
#[tokio::test]
async fn words_of_a_hook_do_not_undo_a_merge() {
    let bench = Bench::new(with_two_stories()).await;
    let script = "echo 'cache: unable to create file /tmp/x' >&2; exit 0";
    bench.user_hook("post-merge", script);
    assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
    assert!(bench.subjects().starts_with("Merge branch 'topic'"));
}

/// Un rebase cominciato dal terminale può controllare ogni commit: un controllo fallito non si salta.
#[tokio::test]
async fn a_failed_check_stops_a_rebase_again() {
    let test = with_conflict();
    test.write("last.txt", "last\n");
    test.commit("Last");
    let script = "#!/bin/sh\necho x >> ../checks\nexit 1\n";
    std::fs::write(test.parent().join("check.sh"), script).unwrap();
    let bench = Bench::new(test).await;
    bench.terminal(&["rebase", "--exec", "sh ../check.sh", "topic"]);
    // Anche un comando scelto dall'utente si mostra: Talea non sa chi ha cominciato.
    let seen = bench.call("repo.programs", json!({ "paths": [] })).await;
    let programs = json!({ "programs": seen["programs"] });
    bench.call("repo.trust", programs).await;
    bench.call("conflict.choose", side("theirs")).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, json!({ "kind": "paused" }));
    let checks = std::fs::read_to_string(bench.test.parent().join("checks")).unwrap();
    assert_eq!(checks.lines().count(), 1);
}

/// `topic` ha tre commit, il primo in conflitto con `main`.
fn with_series() -> TestRepository {
    let test = with_topic();
    test.git(&["switch", "--quiet", "topic"]);
    test.write("b.txt", "b\n");
    test.commit("B");
    test.write("c.txt", "c\n");
    test.commit("C");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    test
}

/// Se un file nuovo impedisce di applicare un commit di una serie, git poi lo salterebbe in silenzio.
#[tokio::test]
async fn no_commit_of_a_series_is_left_out() {
    let test = with_series();
    test.write("b.txt", "mine\n");
    let bench = Bench::new(test).await;
    bench.terminal(&["cherry-pick", "topic~2", "topic~1", "topic"]);
    assert_eq!(bench.status().await["paused"]["remaining"], 2);
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(
        bench.call("paused.continue", json!({})).await,
        blocked(&["b.txt"])
    );
    // Finché c'è si resta fermi lì, quante volte si voglia riprovare.
    assert_eq!(
        bench.call("paused.continue", json!({})).await,
        blocked(&["b.txt"])
    );
    std::fs::remove_file(bench.test.work_tree().join("b.txt")).unwrap();
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "C, B, Topic, Main, Second, First commit");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.subjects(), "Main, Second, First commit");
}

/// Fermare una serie a metà lascerebbe i file a metà: va fino in fondo.
#[tokio::test]
async fn a_series_is_not_interrupted() {
    let bench = Bench::new(with_series()).await;
    bench.terminal(&["cherry-pick", "topic~2", "topic~1", "topic"]);
    bench.call("conflict.choose", side("theirs")).await;
    bench.user_hook("post-commit", "touch ../running; sleep 0.3; exit 0");
    let interrupting = async {
        bench.test.wait_for("running").await;
        bench.call("commit.interrupt", json!({})).await;
    };
    let (outcome, ()) = tokio::join!(bench.call("paused.continue", json!({})), interrupting);
    assert_eq!(outcome, done(false));
    assert_eq!(bench.subjects(), "C, B, Topic, Main, Second, First commit");
}

/// Git si rifiuta di continuare un rebase con altre modifiche, e non dice quali.
#[tokio::test]
async fn changes_that_stop_a_rebase_are_named() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.call("conflict.choose", side("theirs")).await;
    bench.test.write("README.md", "changed too\n");
    for operation in ["paused.continue", "paused.skip"] {
        let outcome = bench.call(operation, json!({})).await;
        assert_eq!(outcome, blocked(&["README.md"]), "{operation}");
    }
    assert_eq!(bench.text("README.md").unwrap(), "changed too\n");
    let files = json!({ "files": ["README.md"] });
    bench.call("stage.files", files).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
}

/// Ciò che l'unione ha portato deve entrare nel suo commit: togliendolo dallo stage, o cambiandolo ancora,
/// ne resterebbe fuori senza che nessuno se ne accorga.
#[tokio::test]
async fn nothing_brought_by_a_merge_is_left_out() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("theirs")).await;
    let files = json!({ "files": ["topic.txt"] });
    bench.call("unstage.files", files.clone()).await;
    bench.test.write("shared.txt", "corrected again\n");
    bench.test.write("README.md", "not about the merge\n");
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, blocked(&["shared.txt", "topic.txt"]));
    bench.call("stage.files", files).await;
    bench
        .call("conflict.resolve", json!({ "path": "shared.txt" }))
        .await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(
        bench.test.git(&["show", "HEAD:shared.txt"]),
        "corrected again"
    );
    assert_eq!(bench.test.git(&["show", "HEAD:topic.txt"]), "topic");
}

/// Un file del commit successivo è aperto in un altro programma. Chiuso quello, si continua.
#[cfg(windows)]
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

/// Con `rebase.updateRefs` si spostano più branch insieme: se non riesce tornano tutti.
#[cfg(windows)]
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

/// Una patch che non cambia più nulla non si salta da sola: è arrivata per posta, e decide l'utente.
#[tokio::test]
async fn an_empty_patch_waits_for_the_user() {
    let bench = Bench::new(with_conflict()).await;
    let patches = [
        "format-patch",
        "--quiet",
        "-1",
        "topic",
        "--output=../patch",
    ];
    bench.terminal(&patches);
    bench.terminal(&["am", "--3way", "../patch"]);
    let paused = bench.status().await["paused"].clone();
    assert_eq!(
        paused,
        json!({ "kind": "apply_patches", "step": 1, "total": 1 })
    );
    bench.call("conflict.choose", side("ours")).await;
    let files = json!({ "files": ["topic.txt"] });
    bench.call("unstage.files", files).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, json!({ "kind": "unchanged" }));
    assert_eq!(bench.status().await["paused"], paused);
    assert_eq!(bench.call("paused.skip", json!({})).await["kind"], "done");
    assert_eq!(bench.status().await["paused"], Value::Null);
}

/// Fermato mentre git ha prenotato il branch: il repository non deve restare bloccato.
#[tokio::test]
async fn an_interruption_does_not_leave_the_branch_locked() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    let script = "if [ \"$1\" = prepared ]; then touch ../running; sleep 5; fi; exit 0";
    bench.user_hook("reference-transaction", script);
    let interrupting = async {
        bench.test.wait_for("running").await;
        bench.call("commit.interrupt", json!({})).await;
    };
    let continuing = bench.try_call("paused.continue", json!({}));
    let (stopped, ()) = tokio::join!(continuing, interrupting);
    assert_eq!(stopped, Err(ErrorCode::ChangeInterrupted));
    bench.user_hook("reference-transaction", "exit 0");
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
}

/// I segni di un conflitto non finiscono in un commit, neppure registrando tutto con un clic.
#[tokio::test]
async fn a_file_in_conflict_is_not_committed() {
    let test = TestRepository::with_commit();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    bench.test.write("README.md", "other\n");
    bench.test.commit("Other");
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, conflicts());
    for files in [json!([]), json!(["README.md"])] {
        let input = json!({ "message": "x", "files": files });
        let refused = bench.try_call("commit.create", input).await;
        assert_eq!(refused, Err(ErrorCode::ConflictsLeft));
    }
}
