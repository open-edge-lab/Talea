//! Branch e tag, e il loro ritorno indietro.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::Bench;

/// `topic` cambia `shared.txt` e aggiunge `topic.txt`.
fn with_topic() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test
}

fn done(is_work_stashed: bool) -> Value {
    json!({ "kind": "done", "isWorkStashed": is_work_stashed })
}

/// Va avanti con un'operazione e torna indietro: tutto deve essere identico a prima.
async fn there_and_back(bench: &Bench, operation: &str, input: Value) -> Value {
    let before = bench.picture();
    let outcome = bench.call(operation, input).await;
    let after = bench.picture();
    assert_ne!(after, before, "{operation} changed nothing");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before, "{operation} was not undone");
    outcome
}

#[tokio::test]
async fn switching_keeps_local_changes_that_are_not_in_the_way() {
    let test = with_topic();
    test.write("README.md", "mine\n");
    test.write("staged.txt", "staged\n");
    test.git(&["add", "staged.txt"]);
    let bench = Bench::new(test).await;
    let input = json!({ "name": "topic", "localChanges": "keep" });
    let outcome = there_and_back(&bench, "branch.switch", input.clone()).await;
    assert_eq!(outcome, done(false));

    bench.call("branch.switch", input).await;
    assert_eq!(bench.test.git(&["branch", "--show-current"]), "topic");
    assert_eq!(bench.test.read("README.md").unwrap(), b"mine\n");
}

#[tokio::test]
async fn changes_in_the_way_are_put_aside_and_come_back() {
    let test = with_topic();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    test.write("README.md", "staged\n");
    test.git(&["add", "README.md"]);
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let input = |local_changes| json!({ "name": "topic", "localChanges": local_changes });

    let blocked = bench.call("branch.switch", input("keep")).await;
    assert_eq!(
        blocked,
        json!({ "kind": "blocked", "files": ["shared.txt"] })
    );
    assert_eq!(bench.picture(), before);

    let outcome = bench.call("branch.switch", input("put_aside")).await;
    assert_eq!(outcome, done(false));
    let shared = bench.test.read("shared.txt").unwrap();
    assert_eq!(shared, b"TOPIC\nb\nc\nd\ne\nf\ng\nMINE\n");
    assert_eq!(bench.test.git(&["stash", "list"]), "");
    assert_eq!(
        bench.test.git(&["diff", "--cached", "--name-only"]),
        "README.md"
    );
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Le stesse righe cambiate dalle due parti: niente segni di conflitto, le modifiche aspettano da parte.
#[tokio::test]
async fn changes_that_conflict_stay_in_a_stash() {
    let test = with_topic();
    test.write("shared.txt", "MINE\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();

    let input = json!({ "name": "topic", "localChanges": "put_aside" });
    assert_eq!(bench.call("branch.switch", input).await, done(true));
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    assert_eq!(bench.test.git(&["stash", "list"]).lines().count(), 1);

    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.test.git(&["stash", "list"]), "");
}

/// Un file ignorato può contenere delle password: git lo sovrascriverebbe in silenzio.
#[tokio::test]
async fn ignored_files_are_never_overwritten() {
    let test = with_topic();
    test.git(&["config", "core.excludesFile", "../ignored"]);
    std::fs::write(test.parent().join("ignored"), "topic.txt\n").unwrap();
    test.write("topic.txt", "secret\n");
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();

    let input = json!({ "name": "topic", "localChanges": "keep" });
    let blocked = bench.call("branch.switch", input).await;
    assert_eq!(
        blocked,
        json!({ "kind": "blocked", "files": ["topic.txt"] })
    );
    let input = json!({ "name": "topic", "localChanges": "put_aside" });
    let refused = bench.try_call("branch.switch", input).await;
    assert_eq!(refused, Err(ErrorCode::FilesInTheWay));
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.test.read("topic.txt").unwrap(), b"secret\n");
}

#[tokio::test]
async fn branches_are_created_renamed_and_deleted_reversibly() {
    let test = with_topic();
    test.git(&["remote", "add", "origin", "../nowhere"]);
    test.git(&["update-ref", "refs/remotes/origin/far", "topic"]);
    test.git(&["config", "branch.topic.remote", "origin"]);
    test.git(&["config", "branch.topic.merge", "refs/heads/topic"]);
    let bench = Bench::new(test).await;
    let topic = bench.test.git(&["rev-parse", "topic"]);
    let settings = || bench.test.git(&["config", "--get-regexp", "^branch\\."]);
    let known = settings();

    let create = |switch: Value| json!({ "name": "new/one", "start": topic, "switch": switch });
    there_and_back(&bench, "branch.create", create(Value::Null)).await;
    there_and_back(&bench, "branch.create", create(json!("keep"))).await;
    let track = json!({ "remote": "origin", "name": "far", "localChanges": "keep" });
    there_and_back(&bench, "branch.track", track).await;
    let detach = json!({ "commit": topic, "localChanges": "keep" });
    there_and_back(&bench, "head.detach", detach).await;
    let rename = json!({ "name": "topic", "newName": "renamed" });
    there_and_back(&bench, "branch.rename", rename).await;
    let delete = json!({ "name": "topic" });
    there_and_back(&bench, "branch.delete_unmerged", delete.clone()).await;
    assert_eq!(settings(), known);

    // Il commit di `topic` si trova anche nel branch remoto: eliminandolo non si perde nulla.
    let deleted = there_and_back(&bench, "branch.delete", delete.clone()).await;
    assert_eq!(deleted, json!({ "kind": "deleted" }));
    bench
        .test
        .git(&["update-ref", "-d", "refs/remotes/origin/far"]);
    let unmerged = bench.call("branch.delete", delete).await;
    assert_eq!(unmerged, json!({ "kind": "unmerged", "commits": 1 }));
}

#[tokio::test]
async fn names_already_taken_are_refused() {
    let bench = Bench::new(with_topic()).await;
    let head = bench.test.git(&["rev-parse", "HEAD"]);
    let before = bench.picture();
    for (name, switch) in [
        ("topic", Value::Null),
        ("topic", json!("keep")),
        ("topic/below", Value::Null),
        ("topic/below", json!("keep")),
    ] {
        let input = json!({ "name": name, "start": head, "switch": switch });
        let refused = bench.try_call("branch.create", input).await;
        assert_eq!(refused, Err(ErrorCode::NameTaken), "{name} {switch}");
    }
    let rename = json!({ "name": "topic", "newName": "main" });
    let refused = bench.try_call("branch.rename", rename).await;
    assert_eq!(refused, Err(ErrorCode::NameTaken));
    let delete = json!({ "name": "main" });
    let refused = bench.try_call("branch.delete_unmerged", delete).await;
    assert_eq!(refused, Err(ErrorCode::BranchInUse));
    let invalid = json!({ "name": "-D", "start": head, "switch": null });
    let refused = bench.try_call("branch.create", invalid).await;
    assert_eq!(refused, Err(ErrorCode::OperationInputInvalid));
    assert_eq!(bench.picture(), before);
}

#[tokio::test]
async fn tags_are_created_and_deleted_reversibly() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    let commit = bench.test.git(&["rev-parse", "HEAD"]);
    for message in [Value::Null, json!("Però\n\n# 1")] {
        let input = json!({ "name": "v1", "commit": commit, "message": message });
        there_and_back(&bench, "tag.create", input.clone()).await;
        bench.call("tag.create", input.clone()).await;
        let refused = bench.try_call("tag.create", input).await;
        assert_eq!(refused, Err(ErrorCode::NameTaken));
        there_and_back(&bench, "tag.delete", json!({ "name": "v1" })).await;
        bench.call("tag.delete", json!({ "name": "v1" })).await;
    }
}

/// Su Windows git cambia branch anche se non riesce a sostituire un file, e risponde che va tutto bene.
#[cfg(windows)]
#[tokio::test]
async fn a_file_in_use_does_not_leave_a_switch_half_done() {
    use std::os::windows::fs::OpenOptionsExt;

    /// Permette agli altri di leggere e scrivere, ma non di eliminare: fanno così molti editor.
    const SHARE_READ_AND_WRITE: u32 = 3;

    let test = with_topic();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_AND_WRITE)
        .open(bench.test.work_tree().join("shared.txt"))
        .unwrap();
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
