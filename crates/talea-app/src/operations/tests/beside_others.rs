//! Mentre Talea lavora qualcun altro usa lo stesso repository, dal terminale o da una cartella collegata. Ciò che fa non è di
//! Talea: se un'operazione non riesce, o la si annulla, deve restare.

use std::time::Duration;

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::bench::{
    Bench, conflicts, done, merge_topic as merge, rebase_topic as rebase, side, with_conflict,
    with_two_stories,
};
use super::meanwhile::{WAIT, WRITTEN, call_and_act};

/// I file che scrive l'utente mentre un hook lavora.
const MINE: &[&str] = &["README.md", "own.txt", "mine.txt"];

/// L'utente mette in stage i suoi file e prova a registrarli, ma nemmeno il suo commit è permesso. Quei file li conosce
/// anche git, e in stage sono come sul disco: non per questo li ha scritti l'operazione.
#[tokio::test]
async fn files_of_a_refused_commit_stay() {
    let operations = [
        "merge.start",
        "commit.cherry_pick",
        "commit.revert",
        "rebase.start",
    ];
    for operation in operations {
        let test = with_two_stories();
        // Solo questo branch lo contiene: per git è fra i file diversi dall'altro.
        test.write("own.txt", "own\n");
        test.commit("Own");
        let bench = Bench::new(test).await;
        let commit = |name| bench.test.git(&["rev-parse", name]);
        let (input, hook) = match operation {
            "merge.start" => (merge("keep"), "pre-merge-commit"),
            "rebase.start" => (rebase("keep"), "prepare-commit-msg"),
            "commit.revert" => (json!({ "commit": commit("HEAD~1") }), "prepare-commit-msg"),
            _ => (json!({ "commit": commit("topic") }), "prepare-commit-msg"),
        };
        let mut input = input;
        input["localChanges"] = json!("keep");
        bench.user_hook(hook, &format!("{WAIT}; exit 1"));
        bench.user_hook("pre-commit", "exit 1");
        let before = bench.subjects();
        let outcome = call_and_act(&bench, operation, input, || {
            for name in MINE {
                bench.test.write(name, WRITTEN);
            }
            bench.terminal(&[&["add"], MINE].concat());
            bench.terminal(&["commit", "--quiet", "--message", "Refused"]);
        });
        let outcome = outcome.await;
        assert_ne!(outcome, Ok(done(false)), "{operation}");
        assert_eq!(bench.subjects(), before, "{operation}");
        for name in MINE {
            assert_eq!(bench.text(name).as_deref(), Some(WRITTEN), "{operation}");
        }
        // Ciò che ha scritto l'operazione non c'è più.
        assert!(bench.text("main.txt").is_some(), "{operation}");
        assert_eq!(bench.text("topic.txt"), None, "{operation}");
        assert_eq!(bench.trashed(), "", "{operation}");
    }
}

/// Con un rebase in corso, in una cartella collegata si continua a lavorare su un altro branch.
#[tokio::test]
async fn a_branch_moved_by_others_stays() {
    for is_allowed in [false, true] {
        let test = with_two_stories();
        test.git(&["branch", "other"]);
        test.git(&["worktree", "add", "--quiet", "../linked", "other"]);
        let linked = test.parent().join("linked");
        let bench = Bench::new(test).await;
        let code = u8::from(!is_allowed);
        let hook = format!("[ -e ../written ] || {{ {WAIT}; exit {code}; }}");
        bench.user_hook("prepare-commit-msg", &hook);
        let outcome = call_and_act(&bench, "rebase.start", rebase("keep"), || {
            std::fs::write(linked.join("work.txt"), WRITTEN).unwrap();
            let linked = linked.to_str().unwrap();
            bench.terminal(&["-C", linked, "add", "work.txt"]);
            let commit = ["commit", "--quiet", "--no-verify", "--message", "Work"];
            let hooks = ["-c", "core.hooksPath=/nowhere"];
            bench.terminal(&[&["-C", linked], &hooks[..], &commit].concat());
        });
        assert_eq!(outcome.await == Ok(done(false)), is_allowed);
        if is_allowed {
            // In una cartella collegata un branch è occupato: lo si lascia, e nulla protegge più quel commit.
            bench.terminal(&[
                "-C",
                linked.to_str().unwrap(),
                "switch",
                "--quiet",
                "--detach",
            ]);
            bench.call("undo.last", json!({})).await;
        }
        let other = bench.test.git(&["log", "-1", "--format=%s", "other"]);
        assert_eq!(other, "Work", "{is_allowed}");
        assert!(bench.subjects().starts_with("Main, "), "{is_allowed}");
    }
}

/// Ciò che l'utente ha registrato mentre un rebase era fermo resta nel branch, e annullando se ne andrebbe.
#[tokio::test]
async fn commits_made_during_a_pause_are_not_undone() {
    let bench = Bench::new(with_conflict()).await;
    assert_eq!(
        bench.call("rebase.start", rebase("keep")).await,
        conflicts()
    );
    bench.test.write("shared.txt", "BOTH\n");
    bench.terminal(&["add", "shared.txt"]);
    bench.terminal(&["commit", "--quiet", "--message", "Main, resolved"]);
    bench.test.write("fix.txt", "fix\n");
    bench.terminal(&["add", "fix.txt"]);
    bench.terminal(&["commit", "--quiet", "--message", "Fix"]);
    bench.call("paused.continue", json!({})).await;
    assert_eq!(bench.status().await["paused"], Value::Null);
    assert!(bench.subjects().starts_with("Fix, Main, resolved, "));
    assert_eq!(bench.next_undo().await, Value::Null);
}

/// Lo stesso, ma il commit arriva quando quello dell'unione c'è già, mentre un hook lavora ancora.
#[tokio::test]
async fn a_commit_made_after_a_resolved_merge_is_not_undone() {
    let bench = Bench::new(with_conflict()).await;
    bench.user_hook(
        "post-commit",
        &format!("[ -e ../written ] || {{ {WAIT}; }}"),
    );
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    bench.call("conflict.choose", side("theirs")).await;
    let outcome = call_and_act(&bench, "paused.continue", json!({}), || {
        bench.test.write("fix.txt", "fix\n");
        bench.terminal(&["add", "fix.txt"]);
        let commit = ["commit", "--quiet", "--no-verify", "--message", "Fix"];
        let hooks = ["-c", "core.hooksPath=/nowhere"];
        bench.terminal(&[&hooks[..], &commit].concat());
    });
    assert_eq!(outcome.await, Ok(done(false)));
    assert!(bench.subjects().starts_with("Fix, Merge branch 'topic', "));
    assert_eq!(bench.next_undo().await, Value::Null);
}

/// Due commit insieme, uno da Talea e uno dal terminale.
#[tokio::test]
async fn a_commit_beside_ours_is_not_taken_for_ours() {
    for is_allowed in [true, false] {
        let test = with_two_stories();
        test.write("main.txt", "ready\n");
        test.git(&["add", "main.txt"]);
        let bench = Bench::new(test).await;
        let code = u8::from(!is_allowed);
        bench.user_hook("pre-commit", &format!("{WAIT}; exit {code}"));
        let input = json!({ "message": "Mine", "files": [] });
        let outcome = call_and_act(&bench, "commit.create", input, || {
            bench.test.write("README.md", WRITTEN);
            let options = ["commit", "--quiet", "--no-verify", "--message", "Fix"];
            bench.terminal(&[&options[..], &["--only", "README.md"]].concat());
        });
        let outcome = outcome.await;
        let subjects = bench.subjects();
        assert_eq!(bench.next_undo().await, Value::Null, "{subjects}");
        // Se intanto il branch si è mosso, git non crea il suo.
        let expected = if is_allowed {
            Err(ErrorCode::FilesChanged)
        } else {
            Ok(json!({ "kind": "refused", "output": "" }))
        };
        assert_eq!(outcome, expected);
        assert!(subjects.starts_with("Fix, Main, "), "{subjects}");
        assert_eq!(
            bench.test.git(&["diff", "--cached", "--name-only"]),
            "main.txt"
        );
    }
}

/// Un altro programma occupa lo stage, fa qualcosa e lo lascia. Talea ha già guardato com'è il repository, e aspetta il suo
/// turno.
async fn call_after(
    bench: &Bench,
    operation: &str,
    input: Value,
    act: impl FnOnce(),
) -> Result<Value, ErrorCode> {
    let lock = bench.test.work_tree().join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let looks = bench.started("status").await;
    let act = async {
        while bench.started("status").await == looks {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        act();
        std::fs::remove_file(&lock).unwrap();
    };
    let (outcome, ()) = tokio::join!(bench.try_call(operation, input), act);
    outcome
}

/// Crea un commit come lo lascerebbe `git commit --all`, senza passare dallo stage occupato.
fn commit_everything(bench: &Bench, subject: &str) {
    let folder = bench.test.work_tree().join(".git");
    let (stage, other) = (folder.join("index"), folder.join("other-index"));
    std::fs::copy(&stage, &other).unwrap();
    let git = |arguments: &[&str]| {
        let mut git = std::process::Command::new("git");
        let git = git.args(arguments).current_dir(bench.test.work_tree());
        let git = git
            .envs(bench.test.variables())
            .env("GIT_INDEX_FILE", &other);
        let output = git.output().unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["add", "--all"]);
    let tree = git(&["write-tree"]);
    let commit = git(&["commit-tree", "-p", "HEAD", "-m", subject, &tree]);
    let reason = format!("commit: {subject}");
    git(&["update-ref", "-m", &reason, "HEAD", &commit]);
    std::fs::rename(other, stage).unwrap();
}

/// Riportando indietro il branch, il commit appena creato da qualcun altro resterebbe fuori.
#[tokio::test]
async fn a_commit_made_just_before_a_reset_stays() {
    for operation in ["branch.reset", "branch.reset_hard", "undo.last"] {
        let test = with_two_stories();
        test.write("README.md", "in progress\n");
        let target = test.git(&["rev-parse", "HEAD~1"]);
        let bench = Bench::new(test).await;
        let mut input = json!({ "commit": target });
        if operation == "undo.last" {
            assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
            input = json!({});
        }
        let outcome = call_after(&bench, operation, input, || {
            bench.test.write("README.md", WRITTEN);
            bench.test.write("new.txt", WRITTEN);
            commit_everything(&bench, "Fix");
        });
        let outcome = outcome.await;
        assert_eq!(outcome, Err(ErrorCode::FilesChanged), "{operation}");
        assert!(bench.subjects().starts_with("Fix, "), "{operation}");
        for name in ["README.md", "new.txt"] {
            assert_eq!(bench.text(name).as_deref(), Some(WRITTEN), "{operation}");
        }
        assert_eq!(
            bench.test.git(&["status", "--porcelain"]),
            "",
            "{operation}"
        );
    }
}

/// Talea sta per creare un branch, e qualcun altro ne crea uno con lo stesso nome e ci lavora.
#[tokio::test]
async fn a_branch_created_by_others_stays() {
    let test = with_two_stories();
    let start = test.git(&["rev-parse", "HEAD"]);
    let bench = Bench::new(test).await;
    let input = json!({ "name": "topic-2", "start": start, "switch": "keep" });
    let outcome = call_after(&bench, "branch.create", input, || {
        let commit = ["commit-tree", "-p", "HEAD", "-m", "Work", "HEAD^{tree}"];
        let commit = bench.test.git(&commit);
        bench
            .test
            .git(&["update-ref", "refs/heads/topic-2", &commit]);
    });
    assert_eq!(outcome.await, Err(ErrorCode::NameTaken));
    let subject = bench.test.git(&["log", "-1", "--format=%s", "topic-2"]);
    assert_eq!(subject, "Work");
    assert_eq!(bench.test.git(&["branch", "--show-current"]), "main");
}
