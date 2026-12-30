//! Un commit creato da Talea mentre qualcun altro ne crea uno, o corregge il suo.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::bench::{Bench, with_two_stories};
use super::beside_others::WITHOUT_HOOKS;
use super::meanwhile::{WAIT, WRITTEN, call_and_act};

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

/// Quello dal terminale arriva dopo, e ha per caso lo stesso titolo.
#[tokio::test]
async fn a_commit_with_our_title_is_not_undone() {
    let test = with_two_stories();
    test.write("main.txt", "ready\n");
    let bench = Bench::new(test).await;
    let hook = format!("[ -e ../written ] || {{ {WAIT}; }}");
    bench.user_hook("post-commit", &hook);
    let input = json!({ "message": "Work", "files": ["main.txt"] });
    let outcome = call_and_act(&bench, "commit.create", input, || {
        bench.test.write("README.md", WRITTEN);
        let commit = ["commit", "--quiet", "--all", "--message", "Work"];
        bench.terminal(&[WITHOUT_HOOKS, &commit].concat());
    });
    assert_eq!(outcome.await.unwrap()["kind"], "created");
    assert!(bench.subjects().starts_with("Work, Work, Main, "));
    assert_eq!(bench.next_undo().await, Value::Null);
}

/// Un hook corregge il commit appena creato, titolo compreso, o lo sostituisce: resta quello, e si annulla come gli
/// altri.
#[tokio::test]
async fn a_commit_corrected_by_a_hook_can_be_undone() {
    let amend = "git commit --quiet --amend --message 'T-1 Mine'";
    let replace = "git reset --quiet --soft \
        $(git commit-tree -p HEAD~1 -m 'T-1 Mine' 'HEAD^{tree}')";
    for (operation, correct) in [
        ("commit.create", amend),
        ("commit.amend", amend),
        ("commit.create", replace),
        ("commit.amend", replace),
    ] {
        let test = with_two_stories();
        test.write("README.md", "mine\n");
        let mut input = json!({ "message": "Mine" });
        if operation == "commit.create" {
            input["files"] = json!(["README.md"]);
        } else {
            test.git(&["add", "README.md"]);
        }
        let bench = Bench::new(test).await;
        let hook = format!("[ -e ../once ] || {{ touch ../once; {correct}; }}");
        bench.user_hook("post-commit", &hook);
        let before = (bench.subjects(), bench.picture());
        let created = bench.call(operation, input).await;
        assert_eq!(created["kind"], "created");
        assert_eq!(
            created["commit"],
            json!(bench.test.git(&["rev-parse", "HEAD"]))
        );
        assert!(bench.subjects().starts_with("T-1 Mine, "), "{operation}");
        bench.call("undo.last", json!({})).await;
        assert_eq!((bench.subjects(), bench.picture()), before, "{operation}");
    }
}
