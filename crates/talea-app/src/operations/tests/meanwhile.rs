//! Ciò che l'utente scrive mentre un'operazione lavora: un hook o una firma possono durare minuti.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, blocked, done, merge_topic as merge, side, with_conflict, with_two_stories,
};
use super::trust::switch_to_topic;
use super::waiting::stashed;

pub const WRITTEN: &str = "written while the hook was running\n";
/// Ciò che fa un hook per aspettare che l'utente abbia scritto.
pub const WAIT: &str = "touch ../running; \
    while [ ! -e ../written ] && [ $((tries += 1)) -lt 600 ]; do sleep 0.05; done";

/// Fa partire un'operazione e, mentre l'hook aspetta, ciò che fa l'utente.
pub async fn call_and_act(
    bench: &Bench,
    operation: &str,
    input: Value,
    act: impl FnOnce(),
) -> Result<Value, ErrorCode> {
    let act = async {
        bench.test.wait_for("running").await;
        act();
        std::fs::write(bench.test.parent().join("written"), "").unwrap();
    };
    let (outcome, ()) = tokio::join!(bench.try_call(operation, input), act);
    outcome
}

/// Scrive un file mentre l'hook lavora, poi lo lascia finire.
async fn write_meanwhile(bench: &Bench, name: &str) {
    bench.test.wait_for("running").await;
    bench.test.write(name, WRITTEN);
    std::fs::write(bench.test.parent().join("written"), "").unwrap();
}

/// Com'è andata un'operazione durante la quale l'utente ha scritto in `README.md`, che non c'entra.
async fn run_and_write(bench: &Bench, operation: &str, input: Value) -> Result<Value, ErrorCode> {
    let (outcome, ()) = tokio::join!(
        bench.try_call(operation, input),
        write_meanwhile(bench, "README.md")
    );
    assert_eq!(bench.text("README.md").as_deref(), Some(WRITTEN));
    outcome
}

/// Lo stesso, quando l'utente si stanca di aspettare e preme "Interrompi".
async fn interrupt_and_write(bench: &Bench, operation: &str, input: Value) {
    bench.user_hook("pre-commit", "touch ../running; sleep 20; exit 0");
    let interrupt = async {
        write_meanwhile(bench, "README.md").await;
        bench.call("commit.interrupt", json!({})).await
    };
    let (outcome, _) = tokio::join!(bench.try_call(operation, input), interrupt);
    assert_eq!(outcome, Err(ErrorCode::ChangeInterrupted));
    assert_eq!(bench.text("README.md").as_deref(), Some(WRITTEN));
}

#[tokio::test]
async fn a_refused_merge_keeps_them() {
    let bench = Bench::new(with_two_stories()).await;
    let script = format!("{WAIT}; echo 'tests failed' >&2; exit 1");
    bench.user_hook("pre-merge-commit", &script);
    let outcome = run_and_write(&bench, "merge.start", merge("keep")).await;
    assert_eq!(outcome.unwrap()["kind"], "refused");
    assert_eq!(bench.text("topic.txt"), None);
}

/// Il branch è già cambiato quando l'hook fallisce: dal terminale resterebbe così.
#[tokio::test]
async fn a_switch_with_a_failing_hook_keeps_them() {
    let bench = Bench::new(with_two_stories()).await;
    bench.user_hook("post-checkout", &format!("{WAIT}; exit 1"));
    let outcome = run_and_write(&bench, "branch.switch", switch_to_topic("keep")).await;
    assert_eq!(outcome, Ok(done(false)));
    assert_eq!(bench.text("topic.txt").as_deref(), Some("topic\n"));
}

#[tokio::test]
async fn a_refused_copy_keeps_them() {
    let test = with_two_stories();
    let copy = json!({ "commit": test.git(&["rev-parse", "topic"]), "localChanges": "keep" });
    let bench = Bench::new(test).await;
    let script = format!("{WAIT}; echo 'no ticket' >&2; exit 1");
    bench.user_hook("prepare-commit-msg", &script);
    let outcome = run_and_write(&bench, "commit.cherry_pick", copy).await;
    assert_eq!(outcome, Err(ErrorCode::GitCommandFailed));
    assert_eq!(bench.text("topic.txt"), None);
}

/// La firma non riesce, per esempio perché l'utente chiude la finestra che chiede la password.
#[tokio::test]
async fn a_failed_signature_keeps_them() {
    let test = with_two_stories();
    let global = test.global_config();
    let global = global.to_str().unwrap().to_owned();
    let program = test.parent().join("programs/gpg.sh");
    talea_testkit::write_script(&program, &format!("{WAIT}; exit 2"));
    let program = program.to_string_lossy().replace('\\', "/");
    for (key, value) in [("commit.gpgsign", "true"), ("gpg.program", &program)] {
        test.git(&["config", "--file", &global, key, value]);
    }
    let bench = Bench::new(test).await;
    let outcome = run_and_write(&bench, "merge.start", merge("keep")).await;
    assert_eq!(outcome, Err(ErrorCode::SigningFailed));
}

#[tokio::test]
async fn an_interrupted_merge_keeps_them() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    interrupt_and_write(&bench, "paused.continue", json!({})).await;
}

#[tokio::test]
async fn an_interrupted_commit_keeps_them() {
    let test = TestRepository::with_commit();
    test.write("other.txt", "ready\n");
    let bench = Bench::new(test).await;
    let input = json!({ "message": "Slow", "files": ["other.txt"] });
    interrupt_and_write(&bench, "commit.create", input).await;
}

#[tokio::test]
async fn an_undo_with_a_failing_hook_keeps_them() {
    let bench = Bench::new(with_two_stories()).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
    bench.user_hook("post-checkout", &format!("{WAIT}; exit 1"));
    let outcome = run_and_write(&bench, "undo.last", json!({})).await;
    assert_eq!(outcome.unwrap()["change"]["kind"], "merged");
    assert_eq!(bench.text("topic.txt"), None);
}

/// Un controllo (`--exec`) fallisce mentre l'utente scrive.
#[tokio::test]
async fn a_rebase_that_stops_keeps_them() {
    let test = with_conflict();
    test.write("last.txt", "last\n");
    test.commit("Last");
    let script = format!("#!/bin/sh\n{WAIT}\nexit 1\n");
    std::fs::write(test.parent().join("check.sh"), script).unwrap();
    let bench = Bench::new(test).await;
    bench.terminal(&["rebase", "--exec", "sh ../check.sh", "topic"]);
    bench.trust().await;
    bench.call("conflict.choose", side("theirs")).await;
    let outcome = run_and_write(&bench, "paused.continue", json!({})).await;
    assert_eq!(outcome, Ok(blocked(&["README.md"])));
}

#[tokio::test]
async fn a_new_file_stays() {
    let bench = Bench::new(with_two_stories()).await;
    bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit 1"));
    let (outcome, ()) = tokio::join!(
        bench.call("merge.start", merge("keep")),
        write_meanwhile(&bench, "notes.txt")
    );
    assert_eq!(outcome["kind"], "refused");
    assert_eq!(bench.text("notes.txt").as_deref(), Some(WRITTEN));
}

/// Lo stesso file era stato messo da parte: ciò che si scrive dopo resta nella cartella, il resto nello stash.
#[tokio::test]
async fn work_put_aside_and_written_again_is_all_there() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit 1"));
    let outcome = run_and_write(&bench, "merge.start", merge("put_aside")).await;
    assert_eq!(outcome, Err(ErrorCode::LocalChangesStashed));
    assert_eq!(stashed(&bench, "README.md"), "mine");
}

/// Un altro programma salva un file fra la copia e il momento in cui lo si toglie dalla cartella.
#[tokio::test]
async fn a_file_saved_while_it_is_put_aside_is_not_lost() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    test.write("log.txt", "0\n");
    let bench = Bench::new(test).await;
    // Il primo passo riscrive lo stage: in quel momento un editor salva.
    let script =
        "[ -e ../once ] || { touch ../once; echo 'saved by the editor' > README.md; }; exit 0";
    bench.user_hook("post-index-change", script);
    let outcome = bench.try_call("merge.start", merge("put_aside")).await;
    assert_eq!(outcome, Err(ErrorCode::FilesChanged));
    assert_eq!(bench.stashes(), 0);
    assert_eq!(bench.text("log.txt").unwrap(), "0\n");
    assert_eq!(bench.text("README.md").unwrap(), "saved by the editor\n");
}
