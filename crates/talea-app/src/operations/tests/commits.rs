//! Commit, e il loro ritorno indietro.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::Bench;

#[tokio::test]
async fn commits_can_be_undone_and_give_back_their_message() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    bench.test.write("README.md", "changed\n");
    bench.test.git(&["add", "--all"]);
    bench.test.write("new.txt", "new\n");
    let before = bench.picture();
    assert_eq!(bench.next_undo().await, Value::Null);

    let input = json!({ "message": "Subject\n\nBody", "files": [] });
    let created = bench.call("commit.create", input).await;
    assert_eq!(created["kind"], "created");
    assert_eq!(created["commit"], bench.test.git(&["rev-parse", "HEAD"]));
    let after_commit = bench.picture();
    let amended = bench.call("commit.amend", json!({ "message": "Better" }));
    assert_eq!(amended.await["kind"], "created");
    assert_eq!(bench.next_undo().await, "amend");

    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(
        undone["change"],
        json!({ "kind": "amend", "subject": "Better" })
    );
    assert_eq!(bench.picture(), after_commit);
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(undone["message"], "Subject\n\nBody");
    assert_eq!(bench.picture(), before);
    let nothing = bench.try_call("undo.last", json!({})).await;
    assert_eq!(nothing, Err(ErrorCode::NothingToUndo));
}

/// Un commit di tutto, con lo stage vuoto: se un hook lo rifiuta lo stage torna vuoto.
#[tokio::test]
async fn everything_is_committed_at_once_or_nothing_is_staged() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    bench.test.write("README.md", "changed\n");
    bench.test.write("folder/new.txt", "new\n");
    let before = bench.picture();
    let input = json!({ "message": "All", "files": ["README.md", "folder/new.txt"] });

    bench.user_hook("commit-msg", "echo no >&2; exit 1");
    let refused = bench.call("commit.create", input.clone()).await;
    assert_eq!(refused, json!({ "kind": "refused", "output": "no" }));
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.next_undo().await, Value::Null);

    bench.user_hook("commit-msg", "exit 0");
    let created = bench.call("commit.create", input.clone()).await;
    assert_eq!(created["kind"], "created");
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");

    // Se intanto qualcosa è entrato in stage, "tutto" non è più ciò che l'utente vedeva.
    bench.test.write("README.md", "staged\n");
    bench.test.git(&["add", "--all"]);
    let refused = bench.try_call("commit.create", input).await;
    assert_eq!(refused, Err(ErrorCode::FilesChanged));
}

#[tokio::test]
async fn a_commit_can_be_interrupted_only_until_it_exists() {
    let test = TestRepository::with_commit();
    test.write("README.md", "changed\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let input = json!({ "message": "Slow", "files": ["README.md"] });
    let interrupt = async || {
        bench.test.wait_for("started").await;
        bench.call("commit.interrupt", json!({})).await
    };

    bench.user_hook("pre-commit", "touch ../started; sleep 20");
    let commit = bench.try_call("commit.create", input.clone());
    let (interrupted, _) = tokio::join!(commit, interrupt());
    assert_eq!(interrupted, Err(ErrorCode::ChangeInterrupted));
    assert_eq!(bench.picture(), before);

    // Quando parte questo hook il commit c'è già.
    bench.user_hook("pre-commit", "exit 0");
    std::fs::remove_file(bench.test.parent().join("started")).unwrap();
    bench.user_hook("post-commit", "touch ../started; sleep 20");
    let (created, _) = tokio::join!(bench.call("commit.create", input), interrupt());
    assert_eq!(created["commit"], bench.test.git(&["rev-parse", "HEAD"]));
    assert_eq!(bench.next_undo().await, "commit");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.test.git(&["log", "--format=%s"]), "First commit");
}

/// Un commit concluderebbe anche il merge, e Annulla non saprebbe tornare al merge in corso.
#[tokio::test]
async fn a_paused_operation_is_not_completed_by_a_commit() {
    let test = TestRepository::with_commit();
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("README.md", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("README.md", "main\n");
    test.commit("Main");
    test.git_expecting_failure(&["merge", "topic"]);
    test.write("README.md", "both\n");
    test.git(&["add", "--all"]);
    let bench = Bench::new(test).await;
    let before = bench.picture();

    let commit = json!({ "message": "Merged", "files": [] });
    for (operation, input) in [
        ("commit.create", commit),
        ("commit.amend", json!({ "message": "Merged" })),
        ("discard.all", json!({})),
    ] {
        let refused = bench.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::OperationPaused), "{operation}");
    }
    assert_eq!(bench.picture(), before);
}
