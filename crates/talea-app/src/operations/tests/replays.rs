//! Rebase, copia di un commit e commit contrario, quando tutto va bene.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, conflicts, done, side, with_conflict, with_two_stories};

fn onto(branch: &str, local_changes: &str) -> Value {
    json!({ "onto": { "kind": "local", "name": branch }, "localChanges": local_changes })
}

fn commit(id: &str, local_changes: &str) -> Value {
    json!({ "commit": id, "localChanges": local_changes })
}

#[tokio::test]
async fn a_branch_starts_from_another_one() {
    let bench = Bench::new(with_two_stories()).await;
    let git = |arguments: &[&str]| bench.test.git(arguments);
    let outcome = bench
        .there_and_back("rebase.start", onto("topic", "keep"))
        .await;
    assert_eq!(outcome, done(false));
    bench.call("rebase.start", onto("topic", "keep")).await;
    assert_eq!(git(&["log", "--format=%s", "-3"]), "Main\nTopic\nSecond");
    let again = bench.call("rebase.start", onto("topic", "keep")).await;
    assert_eq!(again, json!({ "kind": "unchanged" }));

    // Un rebase non parte con delle modifiche, neppure ai file che non toccherebbe.
    bench.call("undo.last", json!({})).await;
    bench.test.write("README.md", "mine\n");
    let blocked = bench.call("rebase.start", onto("topic", "keep")).await;
    assert_eq!(
        blocked,
        json!({ "kind": "blocked", "files": ["README.md"] })
    );
    let outcome = bench
        .there_and_back("rebase.start", onto("topic", "put_aside"))
        .await;
    assert_eq!(outcome, done(false));
}

/// Chi ha chiesto a git di fare i rebase con le patch non perde le protezioni che valgono solo per l'altro metodo.
#[tokio::test]
async fn a_rebase_uses_the_same_method_whatever_the_configuration() {
    let test = with_conflict();
    test.git(&["config", "rebase.backend", "apply"]);
    let bench = Bench::new(test).await;
    let outcome = bench.call("rebase.start", onto("topic", "keep")).await;
    assert_eq!(outcome, conflicts());
    let folder = bench.test.work_tree().join(".git");
    let found = ["rebase-merge", "rebase-apply"].map(|name| folder.join(name).exists());
    assert_eq!(found, [true, false]);
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Main, Topic, Second, First commit");
}

/// Chi lavora con branch uno sopra l'altro può chiedere a git di spostarli insieme: `middle` segue `main`.
fn with_stacked_branches() -> TestRepository {
    let test = with_two_stories();
    test.git(&["branch", "middle"]);
    test.write("top.txt", "top\n");
    test.commit("Top");
    test.git(&["config", "rebase.updateRefs", "true"]);
    test
}

#[tokio::test]
async fn branches_moved_together_go_back_together() {
    let bench = Bench::new(with_stacked_branches()).await;
    bench
        .there_and_back("rebase.start", onto("topic", "keep"))
        .await;
}

/// Spostare un branch aperto in un'altra cartella farebbe sembrare modificati tutti i suoi file.
#[tokio::test]
async fn a_branch_open_in_another_folder_does_not_go_back() {
    let test = with_stacked_branches();
    let moved_with_others = test.git(&["rev-parse", "middle"]);
    let bench = Bench::new(test).await;
    bench.call("rebase.start", onto("topic", "keep")).await;
    if bench.test.git(&["rev-parse", "middle"]) == moved_with_others {
        // Con la 2.37 git non conosce ancora questa impostazione.
        return;
    }
    let folder = dunce::canonicalize(bench.test.parent()).unwrap();
    let folder = folder.join("middle folder");
    bench.terminal(&["worktree", "add", folder.to_str().unwrap(), "middle"]);
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::UndoNotPossible);
}

#[tokio::test]
async fn a_commit_is_copied_or_undone_by_another_one() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let git = |arguments: &[&str]| bench.test.git(arguments);
    let topic = git(&["rev-parse", "topic"]);

    bench
        .there_and_back("commit.cherry_pick", commit(&topic, "keep"))
        .await;
    bench
        .call("commit.cherry_pick", commit(&topic, "keep"))
        .await;
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Topic");
    assert_eq!(bench.next_undo().await, "cherry_picked");
    // Quelle modifiche ci sono già.
    let before = bench.picture();
    let again = bench.call("commit.cherry_pick", commit(&topic, "keep"));
    assert_eq!(again.await, json!({ "kind": "unchanged" }));
    assert_eq!(bench.picture(), before);

    let copied = git(&["rev-parse", "HEAD"]);
    bench
        .there_and_back("commit.revert", commit(&copied, "keep"))
        .await;
    bench.call("commit.revert", commit(&copied, "keep")).await;
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Revert \"Topic\"");
    assert!(bench.test.read("topic.txt").is_none());
    let before = bench.picture();
    let again = bench.call("commit.revert", commit(&copied, "keep")).await;
    assert_eq!(again, json!({ "kind": "unchanged" }));
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.test.read("README.md").unwrap(), b"mine\n");
}

#[tokio::test]
async fn of_a_merge_the_changes_it_brought_are_copied_or_removed() {
    let test = with_two_stories();
    test.git(&["merge", "--quiet", "--no-ff", "--no-edit", "topic"]);
    test.git(&["branch", "merged"]);
    test.git(&["switch", "--quiet", "--create", "other", "main~2"]);
    let bench = Bench::new(test).await;
    let merge = bench.test.git(&["rev-parse", "merged"]);
    bench
        .there_and_back("commit.cherry_pick", commit(&merge, "keep"))
        .await;
    bench.test.git(&["switch", "--quiet", "merged"]);
    bench
        .there_and_back("commit.revert", commit(&merge, "keep"))
        .await;
}

/// Senza nome ed email git si ferma dopo aver già cambiato file, stage o branch.
#[tokio::test]
async fn an_unknown_author_leaves_everything_as_it_was() {
    let bench = Bench::new(with_two_stories()).await;
    let global = bench.test.global_config();
    let global = global.to_str().unwrap();
    let topic = bench.test.git(&["rev-parse", "topic"]);
    let head = bench.test.git(&["rev-parse", "HEAD"]);
    for section in ["user", "author", "committer"] {
        let _ = std::process::Command::new("git")
            .args(["config", "--file", global, "--remove-section", section])
            .output();
    }
    let branch = json!({ "kind": "local", "name": "topic" });
    for (operation, input) in [
        (
            "merge.start",
            json!({ "branch": branch, "localChanges": "keep" }),
        ),
        ("rebase.start", onto("topic", "keep")),
        ("commit.cherry_pick", commit(&topic, "keep")),
        ("commit.revert", commit(&head, "keep")),
    ] {
        let refused = bench.refused(operation, input).await;
        assert_eq!(refused, ErrorCode::IdentityUnknown, "{operation}");
    }
}

/// Un hook può non permettere il commit di unione: allora non resta nulla a metà.
#[tokio::test]
async fn a_hook_can_refuse_a_merge() {
    let bench = Bench::new(with_two_stories()).await;
    bench.user_hook("pre-merge-commit", "echo 'not on friday' >&2; exit 1");
    let before = bench.picture();
    let input = json!({
        "branch": { "kind": "local", "name": "topic" },
        "localChanges": "keep",
    });
    let refused = bench.call("merge.start", input).await;
    assert_eq!(refused["kind"], "refused");
    assert!(
        refused["output"]
            .as_str()
            .unwrap()
            .contains("not on friday")
    );
    assert_eq!(bench.picture(), before);
}

/// Su Windows git si ferma a metà se un altro programma tiene aperto un file, o finge che vada bene.
#[cfg(windows)]
mod files_in_use {
    use std::fs::File;
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;

    /// Apre `shared.txt`, se c'è, permettendo agli altri di leggerlo e scriverlo ma non di eliminarlo:
    /// fanno così molti editor.
    fn hold(bench: &Bench) -> Option<File> {
        const SHARE_READ_AND_WRITE: u32 = 3;
        let shared = bench.test.work_tree().join("shared.txt");
        let mut options = File::options();
        let options = options.read(true).share_mode(SHARE_READ_AND_WRITE);
        options.open(shared).ok()
    }

    /// Un'operazione che cambia `shared.txt` viene rifiutata senza lasciare nulla a metà, e poi riesce.
    /// Lo stesso vale per il suo ritorno indietro.
    async fn check(operation: &str, input: impl FnOnce(&Bench) -> Value) {
        let test = with_two_stories();
        let bench = Bench::new(test).await;
        let input = input(&bench);
        if input["localChanges"] == "put_aside" {
            bench.test.write("README.md", "mine\n");
        }
        for (operation, input) in [(operation, input), ("undo.last", json!({}))] {
            // Dopo un ritorno a un commit precedente il file può non esserci più.
            if let Some(held) = hold(&bench) {
                let refused = bench.refused(operation, input.clone()).await;
                assert_eq!(refused, ErrorCode::FileNotWritable, "{operation}");
                drop(held);
            }
            bench.call(operation, input).await;
        }
    }

    fn topic(bench: &Bench) -> String {
        bench.test.git(&["rev-parse", "topic"])
    }

    fn merge(local_changes: &str) -> Value {
        let branch = json!({ "kind": "local", "name": "topic" });
        json!({ "branch": branch, "localChanges": local_changes })
    }

    #[tokio::test]
    async fn during_a_merge() {
        check("merge.start", |_| merge("keep")).await;
    }

    #[tokio::test]
    async fn during_a_merge_with_changes_put_aside() {
        check("merge.start", |_| merge("put_aside")).await;
    }

    #[tokio::test]
    async fn during_a_rebase() {
        check("rebase.start", |_| onto("topic", "keep")).await;
    }

    #[tokio::test]
    async fn during_a_cherry_pick() {
        check("commit.cherry_pick", |bench| commit(&topic(bench), "keep")).await;
    }

    /// Qui il file va eliminato, e git avvisa soltanto.
    #[tokio::test]
    async fn during_a_hard_reset() {
        check(
            "branch.reset_hard",
            |bench| json!({ "commit": bench.test.git(&["rev-parse", "main~2"]) }),
        )
        .await;
    }
}
