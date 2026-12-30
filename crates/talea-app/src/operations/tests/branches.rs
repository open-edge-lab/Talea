//! Branch e tag, e il loro ritorno indietro.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, done, with_topic};

#[tokio::test]
async fn switching_keeps_local_changes_that_are_not_in_the_way() {
    let test = with_topic();
    test.write("README.md", "mine\n");
    test.write("staged.txt", "staged\n");
    test.git(&["add", "staged.txt"]);
    let bench = Bench::new(test).await;
    let input = json!({ "name": "topic", "localChanges": "keep" });
    let outcome = bench.there_and_back("branch.switch", input.clone()).await;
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
    for local_changes in ["keep", "put_aside"] {
        let input = json!({ "name": "topic", "localChanges": local_changes });
        let refused = bench.refused("branch.switch", input).await;
        assert_eq!(refused, ErrorCode::FilesInTheWay, "{local_changes}");
    }
    assert_eq!(bench.test.read("topic.txt").unwrap(), b"secret\n");
}

#[tokio::test]
async fn branches_are_created_renamed_and_deleted_reversibly() {
    let test = with_topic();
    test.git(&["remote", "add", "origin", "https://example.com/a.git"]);
    test.git(&["update-ref", "refs/remotes/origin/far", "topic"]);
    test.git(&["config", "branch.topic.remote", "origin"]);
    test.git(&["config", "branch.topic.merge", "refs/heads/topic"]);
    let bench = Bench::new(test).await;
    let topic = bench.test.git(&["rev-parse", "topic"]);
    let settings = || bench.test.git(&["config", "--get-regexp", "^branch\\."]);
    let known = settings();

    let create = |switch: Value| json!({ "name": "new/one", "start": topic, "switch": switch });
    bench
        .there_and_back("branch.create", create(Value::Null))
        .await;
    bench
        .there_and_back("branch.create", create(json!("keep")))
        .await;
    let track = json!({ "remote": "origin", "name": "far", "localChanges": "keep" });
    bench.there_and_back("branch.track", track).await;
    let detach = json!({ "commit": topic, "localChanges": "keep" });
    bench.there_and_back("head.detach", detach).await;
    let rename = json!({ "name": "topic", "newName": "renamed" });
    bench.there_and_back("branch.rename", rename).await;
    let delete = json!({ "name": "topic" });
    bench
        .there_and_back("branch.delete_unmerged", delete.clone())
        .await;
    assert_eq!(settings(), known);

    // Il commit di `topic` si trova anche nel branch remoto: eliminandolo non si perde nulla.
    let deleted = bench.there_and_back("branch.delete", delete.clone()).await;
    assert_eq!(deleted, json!({ "kind": "deleted" }));
    bench
        .test
        .git(&["update-ref", "-d", "refs/remotes/origin/far"]);
    // Dove Talea ha letto un branch appena scaricato non è un posto in cui ritrovare il commit: sparisce da solo.
    let place = "refs/talea/arrived-1-0123";
    bench.test.git(&["update-ref", place, "topic"]);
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

/// Con un branch che si chiama `main.LOCK` non si potrebbe più creare un commit in `main`, e git non lo impedisce.
#[cfg(any(windows, target_os = "macos"))]
#[tokio::test]
async fn names_that_would_block_others_are_refused() {
    let bench = Bench::new(with_topic()).await;
    let head = bench.test.git(&["rev-parse", "HEAD"]);
    let before = bench.picture();
    let mut names = vec!["main.LOCK", "topic.Lock/x"];
    if cfg!(windows) {
        names.extend(["aux", "docs/con.txt"]);
    }
    for name in names {
        let mut attempts = vec![
            ("branch.rename", json!({ "name": "topic", "newName": name })),
            (
                "tag.create",
                json!({ "name": name, "commit": head, "message": null }),
            ),
        ];
        for switch in [Value::Null, json!("keep")] {
            let input = json!({ "name": name, "start": head, "switch": switch });
            attempts.push(("branch.create", input));
        }
        for (operation, input) in attempts {
            let refused = bench.try_call(operation, input).await;
            assert_eq!(
                refused,
                Err(ErrorCode::NameNotAllowed),
                "{operation} {name}"
            );
        }
    }
    assert_eq!(bench.picture(), before);
}

#[tokio::test]
async fn tags_are_created_and_deleted_reversibly() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    let commit = bench.test.git(&["rev-parse", "HEAD"]);
    for message in [Value::Null, json!("Però\n\n# 1")] {
        let input = json!({ "name": "v1", "commit": commit, "message": message });
        bench.there_and_back("tag.create", input.clone()).await;
        bench.call("tag.create", input.clone()).await;
        let refused = bench.try_call("tag.create", input).await;
        assert_eq!(refused, Err(ErrorCode::NameTaken));
        bench
            .there_and_back("tag.delete", json!({ "name": "v1" }))
            .await;
        bench.call("tag.delete", json!({ "name": "v1" })).await;
    }
}
