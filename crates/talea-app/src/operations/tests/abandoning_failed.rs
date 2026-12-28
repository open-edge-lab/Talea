//! Abbandonare un'operazione, o saltare un commit, mentre un altro programma tiene aperto un file. Git si ferma dopo
//! averne già riscritti altri: l'operazione è ancora in pausa, e tutto deve essere com'era.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{TestRepository, write_script};

use super::abandoning::every_operation;
use super::bench::{
    Bench, abandoned, abandoned_with_choices, conflicts, merge_topic as merge,
    rebase_topic as rebase,
};
use super::meanwhile::{WAIT, WRITTEN, call_and_act};

/// `a.txt` e `shared.txt` sono in conflitto. `topic` toglie `gone.txt`, cambia `merged.txt` e aggiunge `topic.txt`.
fn with_two_conflicts() -> TestRepository {
    let test = TestRepository::with_commit();
    for name in ["a.txt", "gone.txt", "merged.txt", "other.txt", "shared.txt"] {
        test.write(name, "old\n");
    }
    test.commit("Files");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.git(&["rm", "--quiet", "gone.txt"]);
    for name in ["a.txt", "merged.txt", "shared.txt", "topic.txt"] {
        test.write(name, "theirs\n");
    }
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    for name in ["a.txt", "shared.txt"] {
        test.write(name, "ours\n");
    }
    test.commit("Main");
    test
}

/// Mentre `shared.txt` è aperto in un altro programma, un'operazione non riesce e non cambia nulla.
async fn fails_without_a_trace(bench: &Bench, operation: &str) {
    let before = bench.picture();
    let held = bench.hold("shared.txt");
    let refused = bench.try_call(operation, json!({})).await;
    drop(held);
    assert_eq!(refused, Err(ErrorCode::FileNotWritable), "{operation}");
    assert_eq!(bench.picture(), before, "{operation}");
    assert_eq!(bench.stashes(), 0, "{operation}");
}

/// Il file aperto altrove non è in conflitto: `git checkout` si lamenta, ma al branch ci arriva. I conflitti del rebase
/// non devono restarci sopra.
#[tokio::test]
async fn a_file_in_use_does_not_leave_conflicts_on_the_branch() {
    let bench = Bench::new(with_two_conflicts()).await;
    let start = bench.picture();
    let paused = bench.call("rebase.start", rebase("keep")).await;
    assert_eq!(paused, conflicts());
    let held = bench.hold("merged.txt");
    let outcome = bench.call("paused.abort", json!({})).await;
    drop(held);
    // Il file è rimasto com'era nel rebase, e sembra una modifica: bisogna dirlo.
    let mut expected = abandoned(false);
    expected["filesLeftBehind"] = json!(["merged.txt"]);
    assert_eq!(outcome, expected);
    let status = bench.status().await;
    assert_eq!(status["paused"], Value::Null);
    assert_eq!(status["conflicted"], json!([]));
    assert_eq!(status["staged"], json!([]));
    bench.terminal(&["restore", "merged.txt"]);
    assert_eq!(bench.picture(), start);
}

/// Il lavoro su un conflitto non è in nessun commit, e nemmeno in stage. Chiuso l'altro programma, si torna indietro.
#[tokio::test]
async fn the_other_conflicts_stay() {
    for index in 0..3 {
        for written in [None, Some("ours and theirs, an hour of work\n")] {
            let test = with_two_conflicts();
            let (operation, input) = every_operation(&test)[index].clone();
            let bench = Bench::new(test).await;
            let start = bench.picture();
            assert_eq!(bench.call(operation, input).await, conflicts());
            if let Some(written) = written {
                bench.test.write("a.txt", written);
            }
            if operation != "merge.start" {
                fails_without_a_trace(&bench, "paused.skip").await;
            }
            fails_without_a_trace(&bench, "paused.abort").await;
            let outcome = bench.call("paused.abort", json!({})).await;
            if let Some(written) = written {
                assert_eq!(outcome, abandoned_with_choices(false), "{operation}");
                assert_eq!(bench.taken_from_stash("a.txt"), written.trim_end());
            } else {
                assert_eq!(outcome, abandoned(false), "{operation}");
            }
            assert_eq!(bench.picture(), start, "{operation}");
        }
    }
}

/// Lo stesso con tutto ciò che si può fare durante una pausa. `merged.txt` può anche tornare a mano com'era prima.
#[tokio::test]
async fn every_other_change_stays() {
    for index in 0..3 {
        for merged in ["mine\n", "old\n"] {
            let test = with_two_conflicts();
            let (operation, input) = every_operation(&test)[index].clone();
            let bench = Bench::new(test).await;
            assert_eq!(bench.call(operation, input).await, conflicts());
            bench.test.write("merged.txt", merged);
            for name in ["README.md", "a.txt", "fresh.txt", "new.txt", "notes.txt"] {
                bench.test.write(name, "mine\n");
            }
            bench.terminal(&["add", "README.md", "fresh.txt"]);
            bench.terminal(&["add", "--intent-to-add", "notes.txt"]);
            for name in ["other.txt", "topic.txt"] {
                std::fs::remove_file(bench.test.work_tree().join(name)).unwrap();
            }
            fails_without_a_trace(&bench, "paused.abort").await;
        }
    }
}

/// Un programma può anche non lasciar leggere un file: allora non si comincia nemmeno.
#[tokio::test]
async fn a_conflict_that_cannot_be_read() {
    use std::os::windows::fs::OpenOptionsExt;

    let bench = Bench::new(with_two_conflicts()).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    let before = bench.picture();
    let mut options = std::fs::File::options();
    let options = options.read(true).write(true).share_mode(0);
    let locked = options.open(bench.test.work_tree().join("a.txt")).unwrap();
    let refused = bench.try_call("paused.abort", json!({})).await;
    drop(locked);
    assert_eq!(refused, Err(ErrorCode::FileNotWritable));
    assert_eq!(bench.picture(), before);
}

/// Mentre git lavora, rallentato da un filtro, l'utente salva un file portato dall'unione e uno in conflitto.
#[tokio::test]
async fn what_is_saved_meanwhile_stays() {
    let test = TestRepository::with_commit();
    let slow = test.parent().join("slow.sh");
    write_script(&slow, &format!("[ -e ../slow ] && {{ {WAIT}; }}; cat"));
    let smudge = format!("sh '{}'", slow.to_string_lossy().replace('\\', "/"));
    let global = test.global_config();
    for (key, value) in [("clean", "cat"), ("smudge", smudge.as_str())] {
        let key = format!("filter.slow.{key}");
        test.git(&["config", "--file", global.to_str().unwrap(), &key, value]);
    }
    test.write(".gitattributes", "aaa.txt filter=slow\n");
    for name in ["a.txt", "aaa.txt", "shared.txt"] {
        test.write(name, "old\n");
    }
    test.commit("Files");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    for name in ["a.txt", "aaa.txt", "shared.txt", "topic.txt"] {
        test.write(name, "theirs\n");
    }
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    for name in ["a.txt", "shared.txt"] {
        test.write(name, "ours\n");
    }
    test.commit("Main");
    let bench = Bench::new(test).await;
    bench.trust().await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    std::fs::write(bench.test.parent().join("slow"), "").unwrap();
    let abandon = call_and_act(&bench, "paused.abort", json!({}), || {
        for name in ["README.md", "a.txt", "topic.txt"] {
            bench.test.write(name, WRITTEN);
        }
    });
    assert_eq!(abandon.await, Ok(abandoned(false)));
    for name in ["README.md", "a.txt", "topic.txt"] {
        assert_eq!(bench.text(name).as_deref(), Some(WRITTEN), "{name}");
    }
    assert_eq!(bench.text("aaa.txt").as_deref(), Some("old\n"));
}

/// Una modifica che non sta sulla versione di partenza finisce in uno stash solo quando si torna davvero indietro.
#[tokio::test]
async fn a_change_waits_until_the_rebase_is_abandoned() {
    let bench = Bench::new(with_two_conflicts()).await;
    assert_eq!(
        bench.call("rebase.start", rebase("keep")).await,
        conflicts()
    );
    bench.test.write("merged.txt", "mine\n");
    fails_without_a_trace(&bench, "paused.abort").await;
    assert_eq!(bench.call("paused.abort", json!({})).await, abandoned(true));
    assert_eq!(bench.stashes(), 1);
}

/// Una cartella al posto di un file, o il contrario: tolto ciò che git ha già rimesso, c'è posto per il resto.
#[tokio::test]
async fn a_file_and_a_folder_with_the_same_name() {
    for (ours, theirs) in [("thing", "thing/inner.txt"), ("thing/inner.txt", "thing")] {
        for (operation, input) in [
            ("merge.start", merge("keep")),
            ("rebase.start", rebase("keep")),
        ] {
            let test = TestRepository::with_commit();
            for name in [ours, "shared.txt"] {
                test.write(name, "old\n");
            }
            test.commit("Files");
            test.git(&["switch", "--quiet", "--create", "topic"]);
            test.git(&["rm", "--quiet", ours]);
            for name in [theirs, "shared.txt"] {
                test.write(name, "theirs\n");
            }
            test.commit("Topic");
            test.git(&["switch", "--quiet", "main"]);
            test.write("shared.txt", "ours\n");
            test.commit("Main");
            let bench = Bench::new(test).await;
            let start = bench.picture();
            assert_eq!(bench.call(operation, input).await, conflicts());
            fails_without_a_trace(&bench, "paused.abort").await;
            let outcome = bench.call("paused.abort", json!({})).await;
            assert_eq!(outcome, abandoned(false), "{operation}, {theirs}");
            assert_eq!(bench.picture(), start, "{operation}, {theirs}");
        }
    }
}

/// Abbandonando delle patch, git riscrive lo stage prima dei file: il conflitto deve restare un conflitto.
#[tokio::test]
async fn patches_stopped_by_a_conflict() {
    let test = TestRepository::with_commit();
    for name in ["conflict.txt", "shared.txt"] {
        test.write(name, "old\n");
    }
    test.commit("Files");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "theirs\n");
    test.commit("First patch");
    test.write("conflict.txt", "theirs\n");
    test.commit("Second patch");
    test.git(&["switch", "--quiet", "main"]);
    test.write("conflict.txt", "ours\n");
    test.commit("Main");
    let patches = [
        "--quiet",
        "--numbered-files",
        "--output-directory",
        "../patches",
    ];
    test.git(&[&["format-patch"], &patches[..], &["main..topic"]].concat());
    let bench = Bench::new(test).await;
    let start = bench.picture();
    bench.terminal(&["am", "--3way", "../patches/1", "../patches/2"]);
    bench.test.write("conflict.txt", "an hour of work\n");
    fails_without_a_trace(&bench, "paused.abort").await;
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned_with_choices(false));
    let written = bench.taken_from_stash("conflict.txt");
    assert_eq!(written, "an hour of work");
    assert_eq!(bench.picture(), start);
}
