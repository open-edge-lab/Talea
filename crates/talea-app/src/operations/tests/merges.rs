//! Unione di branch, avanzamento e ritorno a un commit precedente.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::bench::{Bench, done, with_topic, with_two_stories};

fn topic(local_changes: &str) -> Value {
    json!({ "branch": { "kind": "local", "name": "topic" }, "localChanges": local_changes })
}

#[tokio::test]
async fn a_branch_is_merged_with_the_message_of_git() {
    let test = with_two_stories();
    // Un tag con lo stesso nome: conta il branch.
    test.git(&["tag", "topic", "main~1"]);
    test.git(&["update-ref", "refs/remotes/origin/far", "refs/heads/topic"]);
    test.write("README.md", "mine\n");
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;

    let outcome = bench.there_and_back("merge.start", topic("keep")).await;
    assert_eq!(outcome, done(false));
    let far = json!({
        "branch": { "kind": "remote", "remote": "origin", "name": "far" },
        "localChanges": "keep",
    });
    bench.call("merge.start", far.clone()).await;
    let git = |arguments: &[&str]| bench.test.git(arguments);
    assert_eq!(
        git(&["log", "-1", "--format=%s"]),
        "Merge remote-tracking branch 'origin/far'"
    );
    // Come si chiama la strategia dipende dalla versione di git.
    let moved = git(&["log", "-1", "--format=%gs", "-g"]);
    let expected = "merge origin/far: Merge made by the '";
    assert!(moved.starts_with(expected), "{moved}");
    assert_eq!(bench.test.read("README.md").unwrap(), b"mine\n");
    // Ora contiene già tutto.
    assert_eq!(
        bench.call("merge.start", far).await,
        json!({ "kind": "unchanged" })
    );
    assert_eq!(
        bench.call("merge.start", topic("put_aside")).await,
        json!({ "kind": "unchanged" })
    );
    assert_eq!(git(&["stash", "list"]), "");
}

#[tokio::test]
async fn changes_in_the_way_of_a_merge_come_back_after_it() {
    let test = with_two_stories();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    test.write("README.md", "staged\n");
    test.git(&["add", "README.md"]);
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;

    // Con delle modifiche in stage git si rifiuta e basta, anche se riguardano altri file.
    let blocked = bench.call("merge.start", topic("keep")).await;
    assert_eq!(blocked["kind"], "blocked");
    assert!(
        blocked["files"]
            .as_array()
            .unwrap()
            .contains(&json!("README.md"))
    );

    let outcome = bench
        .there_and_back("merge.start", topic("put_aside"))
        .await;
    assert_eq!(outcome, done(false));
    bench.call("merge.start", topic("put_aside")).await;
    let shared = bench.test.read("shared.txt").unwrap();
    assert_eq!(shared, b"TOPIC\nb\nc\nd\ne\nf\ng\nMINE\n");
    assert_eq!(
        bench.test.git(&["diff", "--cached", "--name-only"]),
        "README.md"
    );
    assert_eq!(bench.test.git(&["stash", "list"]), "");
}

#[tokio::test]
async fn a_branch_moves_forward_only_if_it_has_nothing_of_its_own() {
    let test = with_topic();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let outcome = bench
        .there_and_back("merge.fast_forward", topic("keep"))
        .await;
    assert_eq!(outcome, done(false));
    bench.call("merge.fast_forward", topic("keep")).await;
    let git = |arguments: &[&str]| bench.test.git(arguments);
    assert_eq!(git(&["rev-parse", "main"]), git(&["rev-parse", "topic"]));

    let bench = Bench::new(with_two_stories()).await;
    let refused = bench.refused("merge.fast_forward", topic("keep")).await;
    assert_eq!(refused, ErrorCode::CannotFastForward);
}

/// Un file un tempo registrato e ora ignorato può contenere delle password. Git lo sovrascriverebbe in
/// silenzio, con ognuno di questi comandi.
#[tokio::test]
async fn ignored_files_survive_every_operation() {
    let test = with_topic();
    test.git(&["config", "core.excludesFile", "../ignored"]);
    std::fs::write(test.parent().join("ignored"), "topic.txt\nold.env\n").unwrap();
    // `story` registra `old.env` e poi lo toglie: riapplicandola git lo riscriverebbe.
    test.git(&["switch", "--quiet", "--create", "story", "main"]);
    test.write("old.env", "first\n");
    test.git(&["add", "--force", "old.env"]);
    test.git(&["commit", "--quiet", "--message", "Add"]);
    test.git(&["rm", "--quiet", "old.env"]);
    test.git(&["commit", "--quiet", "--message", "Drop"]);
    let drop = test.git(&["rev-parse", "HEAD"]);
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\n");
    test.commit("Main");
    let tip = test.git(&["rev-parse", "topic"]);
    test.write("topic.txt", "secret\n");
    test.write("old.env", "secret\n");
    let bench = Bench::new(test).await;

    let on = |branch: &str| json!({ "kind": "local", "name": branch });
    for (operation, input) in [
        ("merge.start", json!({ "branch": on("topic") })),
        ("rebase.start", json!({ "onto": on("topic") })),
        ("commit.cherry_pick", json!({ "commit": tip })),
        ("commit.revert", json!({ "commit": drop })),
        ("head.detach", json!({ "commit": tip })),
    ] {
        for local_changes in ["keep", "put_aside"] {
            let mut input = input.clone();
            input["localChanges"] = json!(local_changes);
            let refused = bench.refused(operation, input).await;
            assert_eq!(refused, ErrorCode::FilesInTheWay, "{operation}");
        }
    }
    let input = json!({ "commit": tip });
    let refused = bench.refused("branch.reset_hard", input).await;
    assert_eq!(refused, ErrorCode::FilesInTheWay);

    bench.test.git(&["switch", "--quiet", "story"]);
    let input = json!({ "onto": on("main"), "localChanges": "keep" });
    let refused = bench.refused("rebase.start", input).await;
    assert_eq!(refused, ErrorCode::FilesInTheWay);
}

/// Anche annullando: un file può diventare ignorato dopo l'operazione.
#[tokio::test]
async fn undo_never_overwrites_an_ignored_file() {
    let test = with_topic();
    test.git(&["switch", "--quiet", "topic"]);
    test.git(&["config", "core.excludesFile", "../ignored"]);
    std::fs::write(test.parent().join("ignored"), "topic.txt\n").unwrap();
    let bench = Bench::new(test).await;
    let input = json!({ "name": "main", "localChanges": "keep" });
    bench.call("branch.switch", input).await;
    bench.test.write("topic.txt", "secret\n");

    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::UndoBlocked);
    // Tolto di mezzo il file, si può ancora annullare.
    std::fs::remove_file(bench.test.work_tree().join("topic.txt")).unwrap();
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.test.git(&["branch", "--show-current"]), "topic");
}

#[tokio::test]
async fn undo_waits_for_local_changes_in_its_way() {
    let bench = Bench::new(with_topic()).await;
    let input = json!({ "name": "topic", "localChanges": "keep" });
    bench.call("branch.switch", input).await;
    bench.test.write("shared.txt", "new idea\n");
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::UndoBlocked);
    assert_eq!(bench.next_undo().await, "switched");
}

#[tokio::test]
async fn a_branch_goes_back_with_or_without_its_files() {
    let test = with_two_stories();
    test.write("README.md", "staged\n");
    test.write("added.txt", "added\n");
    test.git(&["add", "--all"]);
    test.write("README.md", "staged and changed\n");
    test.write("new.txt", "new\n");
    let target = test.git(&["rev-parse", "main~2"]);
    let bench = Bench::new(test).await;
    let input = json!({ "commit": target });

    bench.there_and_back("branch.reset", input.clone()).await;
    bench.call("branch.reset", input.clone()).await;
    assert_eq!(bench.test.git(&["rev-parse", "main"]), target);
    assert_eq!(bench.test.git(&["diff", "--cached", "--name-only"]), "");
    assert!(bench.test.read("main.txt").is_some());
    bench.call("undo.last", json!({})).await;

    bench
        .there_and_back("branch.reset_hard", input.clone())
        .await;
    let trash = bench.test.parent().join("trash/added.txt");
    std::fs::remove_file(&trash).unwrap();
    bench.call("branch.reset_hard", input).await;
    assert_eq!(bench.test.git(&["rev-parse", "main"]), target);
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "?? new.txt");
    assert!(trash.exists(), "a new file was deleted");
}

/// Un file nuovo sarebbe sovrascritto: allora non si scarta nulla.
#[tokio::test]
async fn a_new_file_stops_the_return_before_anything_is_discarded() {
    let test = with_topic();
    test.write("README.md", "mine\n");
    test.write("topic.txt", "mine\n");
    let target = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    let input = json!({ "commit": target });
    let refused = bench.refused("branch.reset_hard", input).await;
    assert_eq!(refused, ErrorCode::FilesInTheWay);
}

#[tokio::test]
async fn commits_already_in_a_remote_are_counted() {
    let test = with_two_stories();
    let first = test.git(&["rev-parse", "main~2"]);
    let bench = Bench::new(test).await;
    let since = json!({ "since": { "kind": "commit", "commit": first } });
    assert_eq!(bench.call("history.published", since.clone()).await, 0);
    let remote = "refs/remotes/origin/main";
    bench.test.git(&["update-ref", remote, "main~1"]);
    assert_eq!(bench.call("history.published", since).await, 1);
    bench.test.git(&["update-ref", remote, "main"]);
    let branch = json!({ "kind": "local", "name": "topic" });
    let since = json!({ "since": { "kind": "branch", "branch": branch } });
    assert_eq!(bench.call("history.published", since).await, 1);
}
