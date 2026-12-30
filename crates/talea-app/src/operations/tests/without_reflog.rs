//! Git non ricorda gli spostamenti della testa: glielo ha chiesto l'utente, o `git gc` li ha dimenticati perché da mesi
//! non succedeva nulla. Chi ha creato un commit lo dicono allora solo i commit.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, conflicts, done, merge_topic as merge, rebase_topic as rebase, side, with_conflict,
    with_topic, with_two_stories,
};
use super::beside_others::WITHOUT_HOOKS;
use super::meanwhile::{WAIT, WRITTEN, call_and_act};

#[derive(Debug, Clone, Copy)]
enum Memory {
    Off,
    Expired,
}

fn forget(test: &TestRepository, memory: Memory) {
    match memory {
        Memory::Off => {
            // Lo ha scelto l'utente, per tutti i suoi repository.
            let global = test.global_config();
            let global = ["--file", global.to_str().unwrap()];
            let setting = ["core.logAllRefUpdates", "false"];
            test.git(&[&["config"], &global[..], &setting].concat());
            std::fs::remove_dir_all(test.work_tree().join(".git/logs")).unwrap();
        }
        Memory::Expired => {
            let now = ["--expire=now", "--expire-unreachable=now", "--all"];
            test.git(&[&["reflog", "expire"], &now[..]].concat());
        }
    }
}

/// Ciò che serve a un'operazione, e l'hook che parte quando ha finito.
fn starting(bench: &Bench, operation: &str) -> (Value, &'static str) {
    let commit = |name| bench.test.git(&["rev-parse", name]);
    let picking = |name| json!({ "commit": commit(name), "localChanges": "keep" });
    match operation {
        "merge.start" | "merge.fast_forward" => (merge("keep"), "post-merge"),
        "rebase.start" => (rebase("keep"), "post-rewrite"),
        "commit.revert" => (picking("HEAD"), "post-commit"),
        "commit.cherry_pick" => (picking("topic"), "post-commit"),
        "branch.switch" => (json!({ "name": "topic", "localChanges": "keep" }), ""),
        "commit.create" => {
            bench.test.write("README.md", "mine\n");
            let input = json!({ "message": "Work", "files": ["README.md"] });
            (input, "post-commit")
        }
        "commit.amend" => (json!({ "message": "Better" }), "post-commit"),
        _ => (json!({ "commit": commit("HEAD~1") }), "post-checkout"),
    }
}

#[tokio::test]
async fn an_operation_alone_can_be_undone() {
    let operations = [
        "merge.start",
        "merge.fast_forward",
        "rebase.start",
        "commit.revert",
        "commit.cherry_pick",
        "commit.create",
        "commit.amend",
        "branch.switch",
        "branch.reset",
        "branch.reset_hard",
    ];
    for memory in [Memory::Off, Memory::Expired] {
        for operation in operations {
            let test = match operation {
                "merge.fast_forward" => with_topic(),
                _ => with_two_stories(),
            };
            let bench = Bench::new(test).await;
            let (input, _) = starting(&bench, operation);
            forget(&bench.test, memory);
            println!("{memory:?}, {operation}");
            bench.there_and_back(operation, input).await;
        }
    }
}

/// Mentre l'ultimo hook lavora, dal terminale arriva un altro commit: annullando resterebbe senza branch.
#[tokio::test]
async fn a_commit_of_others_is_not_left_behind() {
    let operations = [
        "merge.start",
        "merge.fast_forward",
        "rebase.start",
        "commit.revert",
        "commit.cherry_pick",
        "commit.create",
    ];
    for memory in [Memory::Off, Memory::Expired] {
        for operation in operations {
            let test = match operation {
                "merge.fast_forward" => with_topic(),
                _ => with_two_stories(),
            };
            let bench = Bench::new(test).await;
            let (input, hook) = starting(&bench, operation);
            forget(&bench.test, memory);
            bench.user_hook(hook, WAIT);
            call_and_act(&bench, operation, input, || commit_a_fix(&bench))
                .await
                .unwrap();
            let case = format!("{memory:?}, {operation}");
            assert!(bench.subjects().starts_with("Fix, "), "{case}");
            assert_eq!(bench.next_undo().await, Value::Null, "{case}");
        }
    }
}

fn commit_a_fix(bench: &Bench) {
    bench.test.write("fix.txt", WRITTEN);
    bench.terminal(&["add", "fix.txt"]);
    let commit = ["commit", "--quiet", "--message", "Fix"];
    bench.terminal(&[WITHOUT_HOOKS, &commit].concat());
}

/// Un'unione che si era fermata finisce con un commit solo, che subito dopo l'utente può aver corretto: i genitori sono
/// gli stessi, e non si capirebbe.
#[tokio::test]
async fn a_merge_that_was_paused_cannot_be_undone() {
    for memory in [Memory::Off, Memory::Expired] {
        for commit in ["Fix", "--amend"] {
            let bench = Bench::new(with_conflict()).await;
            forget(&bench.test, memory);
            assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
            bench.call("conflict.choose", side("theirs")).await;
            bench.user_hook("post-commit", WAIT);
            let outcome = call_and_act(&bench, "paused.continue", json!({}), || {
                if commit == "Fix" {
                    return commit_a_fix(&bench);
                }
                bench.test.write("fix.txt", WRITTEN);
                bench.terminal(&["add", "fix.txt"]);
                let amend = ["commit", "--quiet", "--amend", "--no-edit"];
                bench.terminal(&[WITHOUT_HOOKS, &amend].concat());
            });
            assert_eq!(outcome.await, Ok(done(false)));
            let fixed = bench.test.git(&["show", "HEAD:fix.txt"]) + "\n";
            assert_eq!(fixed, WRITTEN, "{memory:?}, {commit}");
            assert_eq!(bench.next_undo().await, Value::Null, "{memory:?}, {commit}");
        }
    }
}

/// Un branch appena creato si elimina annullando, ma non se qualcuno ci ha già lavorato.
#[tokio::test]
async fn a_new_branch_with_commits_of_others_stays() {
    for memory in [Memory::Off, Memory::Expired] {
        let bench = Bench::new(with_two_stories()).await;
        let start = bench.test.git(&["rev-parse", "topic"]);
        forget(&bench.test, memory);
        bench.user_hook("post-checkout", WAIT);
        let input = json!({ "name": "feature", "start": start, "switch": "keep" });
        let outcome = call_and_act(&bench, "branch.create", input, || commit_a_fix(&bench));
        assert_eq!(outcome.await, Ok(done(false)), "{memory:?}");
        if bench.next_undo().await != Value::Null {
            let refused = bench.try_call("undo.last", json!({})).await;
            assert_eq!(refused, Err(ErrorCode::UndoNotPossible), "{memory:?}");
        }
        let subject = bench.test.git(&["log", "-1", "--format=%s", "feature"]);
        assert_eq!(subject, "Fix", "{memory:?}");
    }
}
