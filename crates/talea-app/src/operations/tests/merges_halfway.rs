//! Unioni che si fermano a metà, trovate da una revisione: ciò che l'utente salva nel frattempo, e ciò che si trova fuori
//! dal repository, non deve cambiare.

use serde_json::json;
#[cfg(windows)]
use talea_testkit::TestRepository;

use super::bench::{Bench, merge_topic as merge, with_two_stories};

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
