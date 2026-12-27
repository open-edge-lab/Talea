//! Unioni che si fermano a metà, trovate da una revisione: ciò che l'utente salva nel frattempo, e ciò che si trova fuori
//! dal repository, non deve cambiare.

use serde_json::json;
use talea_core::ErrorCode;
#[cfg(windows)]
use talea_testkit::TestRepository;

use super::bench::{Bench, done, merge_topic as merge, with_topic, with_two_stories};

const WORK: &str = "an hour of work\n";

/// Mentre l'unione aspetta la firma l'utente continua a scrivere, e mette in stage. Poi la firma non riesce.
#[tokio::test]
async fn what_is_saved_while_a_merge_waits_is_not_replaced() {
    let test = with_two_stories();
    let global = test.global_config();
    let global = global.to_str().unwrap();
    for (key, value) in [("commit.gpgSign", "true"), ("gpg.program", "false")] {
        test.git(&["config", "--file", global, key, value]);
    }
    test.write("README.md", "X1\n");
    let bench = Bench::new(test).await;
    bench.user_hook(
        "pre-merge-commit",
        "touch ../started; while [ ! -e ../go ]; do sleep 0.1; done",
    );
    let writing = async {
        bench.test.wait_for("started").await;
        bench.test.write("README.md", "X2\n");
        bench.test.write("main.txt", "X2 as well\n");
        bench.test.git(&["add", "README.md"]);
        std::fs::write(bench.test.parent().join("go"), "").unwrap();
    };
    let (outcome, ()) = tokio::join!(bench.try_call("merge.start", merge("keep")), writing);
    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(bench.text("README.md").unwrap(), "X2\n");
    assert_eq!(bench.text("main.txt").unwrap(), "X2 as well\n");
    assert_eq!(bench.subjects(), "Main, Second, First commit");
    assert_eq!(bench.status().await["paused"], json!(null));
}

/// Un altro programma occupava lo stage mentre Talea veniva chiusa: git ha annunciato l'unione, e nient'altro.
#[tokio::test]
async fn a_merge_that_never_started_is_not_completed() {
    let test = with_two_stories();
    let topic = test.git(&["rev-parse", "topic"]);
    test.write(".git/MERGE_HEAD", &format!("{topic}\n"));
    test.write(".git/MERGE_MSG", "Merge branch 'topic'\n");
    test.write(".git/MERGE_MODE", "no-ff");
    let bench = Bench::new(test).await;
    assert_eq!(bench.status().await["paused"]["kind"], "merge");
    if knows_merges_before(&bench) {
        let refused = bench.try_call("paused.continue", json!({})).await;
        assert_eq!(refused, Err(ErrorCode::MergeNotStarted));
    }
    assert_eq!(bench.subjects(), "Main, Second, First commit");
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.status().await["paused"], json!(null));
    let merged = bench.call("merge.start", merge("keep")).await;
    assert_eq!(merged, done(false));
    assert_eq!(bench.text("topic.txt").as_deref(), Some("topic\n"));
}

/// Se invece l'altro branch non ha nulla di nuovo, non c'è nulla da perdere.
#[tokio::test]
async fn a_merge_without_news_is_completed() {
    let test = with_topic();
    test.git(&["checkout", "--quiet", "topic", "--", "."]);
    test.commit("The same changes");
    test.git(&["merge", "--quiet", "--no-commit", "topic"]);
    let bench = Bench::new(test).await;
    assert_eq!(bench.status().await["paused"]["kind"], "merge");
    let completed = bench.call("paused.continue", json!({})).await;
    assert_eq!(completed, done(false));
    let parents = bench.test.git(&["log", "-1", "--format=%P"]);
    assert_eq!(parents.split(' ').count(), 2);
}

/// Dalla 2.38 git sa calcolare un'unione senza cominciarla.
fn knows_merges_before(bench: &Bench) -> bool {
    let git = std::env::var("TALEA_GIT").unwrap_or_else(|_| "git".to_owned());
    let mut git = std::process::Command::new(git);
    let git = git.args(["merge-tree", "--write-tree", "main", "topic"]);
    let output = git.current_dir(bench.test.work_tree()).output().unwrap();
    output.status.success()
}

/// Con due strategie git ne prova una dopo l'altra, e in mezzo torna indietro.
#[tokio::test]
async fn a_second_strategy_does_not_delete_hidden_changes() {
    let test = with_two_stories();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Conflict");
    let global = test.global_config();
    let configure = ["config", "--file", global.to_str().unwrap()];
    test.git(&[&configure[..], &["pull.twohead", "ort resolve"]].concat());
    test.git(&["update-index", "--assume-unchanged", "README.md"]);
    test.write("README.md", WORK);
    let bench = Bench::new(test).await;
    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome, json!({ "kind": "conflicts" }));
    assert_eq!(bench.text("README.md").unwrap(), WORK);
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.text("README.md").unwrap(), WORK);
}

/// Una cartella che porta a un'altra, fuori dal repository.
#[cfg(windows)]
fn join(test: &TestRepository, name: &str, target: &str) {
    let arguments = ["/c", "mklink", "/J", name, target];
    let mut command = std::process::Command::new("cmd");
    let output = command
        .args(arguments)
        .current_dir(test.work_tree())
        .output();
    assert!(output.unwrap().status.success(), "{name}");
}

/// Git si ferma a metà. Ciò che si trova dietro a quella cartella non è di questo repository.
#[cfg(windows)]
#[tokio::test]
async fn what_is_behind_a_joined_folder_is_left_alone() {
    for (is_hidden, local_changes) in [(false, "keep"), (true, "keep"), (true, "put_aside")] {
        let test = with_two_stories();
        for branch in ["topic", "main"] {
            test.git(&["switch", "--quiet", branch]);
            test.write("lib/a.c", "a\n");
            test.commit("The same folder");
        }
        let outside = test.parent().join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("a.c"), WORK).unwrap();
        if is_hidden {
            test.git(&["update-index", "--assume-unchanged", "lib/a.c"]);
        }
        std::fs::remove_dir_all(test.work_tree().join("lib")).unwrap();
        join(&test, "lib", "..\\outside");
        let bench = Bench::new(test).await;
        let held = bench.hold("shared.txt");
        let answer = bench.try_call("merge.start", merge(local_changes)).await;
        assert!(answer.is_err(), "{answer:?}");
        drop(held);
        let content = std::fs::read_to_string(outside.join("a.c")).unwrap();
        assert_eq!(content, WORK, "hidden: {is_hidden}, {local_changes}");
    }
}

/// Un filtro lento, come quando Git LFS scarica un file grande, poi un file in uso. Nel frattempo l'utente salva.
#[cfg(windows)]
#[tokio::test]
async fn what_is_saved_while_files_are_written_is_not_replaced() {
    let test = with_two_stories();
    test.git(&["switch", "--quiet", "topic"]);
    test.write(".gitattributes", "*.big filter=slow\n");
    test.write("a.big", "content\n");
    test.commit("Big file");
    test.git(&["switch", "--quiet", "main"]);
    let global = test.global_config();
    let global = global.to_str().unwrap();
    let slow = "touch ../started; while [ ! -e ../go ]; do sleep 0.1; done; cat";
    for (key, value) in [("filter.slow.clean", "cat"), ("filter.slow.smudge", slow)] {
        test.git(&["config", "--file", global, key, value]);
    }
    test.write("README.md", "X1\n");
    let bench = Bench::new(test).await;
    let held = bench.hold("shared.txt");
    let writing = async {
        bench.test.wait_for("started").await;
        bench.test.write("README.md", "X2\n");
        bench.test.write("main.txt", "X2 as well\n");
        std::fs::write(bench.test.parent().join("go"), "").unwrap();
    };
    let (outcome, ()) = tokio::join!(bench.try_call("merge.start", merge("keep")), writing);
    drop(held);
    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(bench.text("README.md").unwrap(), "X2\n");
    assert_eq!(bench.text("main.txt").unwrap(), "X2 as well\n");
    assert_eq!(bench.text("a.big"), None);
    assert_eq!(bench.subjects(), "Main, Second, First commit");
}
