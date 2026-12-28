//! Modifiche messe da parte e cartelle di lavoro collegate, con il loro ritorno indietro.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, blocked, done, with_topic};

/// Modifiche di ogni tipo, anche con fine riga diversi.
fn with_changes() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("file.txt", "a\nb\nc\nd\ne\nf\n");
    test.commit("Second");
    test.write("file.txt", "a\nb\nc\nd\ne\nMINE\r\n");
    test.write("README.md", "staged\n");
    test.git(&["add", "README.md"]);
    test.write("README.md", "staged and changed\n");
    test.write("folder/new.txt", "new\n");
    test
}

async fn only_stash(bench: &Bench) -> Value {
    let references = bench.call("refs.list", json!({})).await;
    references["stashes"][0]["commit"].clone()
}

#[tokio::test]
async fn changes_are_put_aside_and_taken_back() {
    let bench = Bench::new(with_changes()).await;
    let before = bench.picture();

    bench.call("stash.push", json!({ "message": "Mine" })).await;
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    let aside = bench.picture();
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.test.git(&["stash", "list"]), "");

    bench.call("stash.push", json!({ "message": "Mine" })).await;
    let stash = json!({ "stash": only_stash(&bench).await });
    for operation in ["stash.apply", "stash.pop"] {
        let outcome = bench.call(operation, stash.clone()).await;
        assert_eq!(outcome["kind"], "done", "{operation}");
        let is_kept = operation == "stash.apply";
        let left = bench.test.git(&["stash", "list"]);
        assert_eq!(left.contains("Mine"), is_kept, "{operation}");
        assert_eq!(bench.test.read("folder/new.txt").unwrap(), b"new\n");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.picture().len(), aside.len(), "{operation}");
        assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
        assert!(bench.test.git(&["stash", "list"]).contains("Mine"));
    }

    bench.call("stash.drop", stash).await;
    assert_eq!(bench.test.git(&["stash", "list"]), "");
    bench.call("undo.last", json!({})).await;
    assert!(bench.test.git(&["stash", "list"]).contains("Mine"));
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);

    bench.call("discard.all", json!({})).await;
    let nothing = bench.try_call("stash.push", json!({ "message": null }));
    assert_eq!(nothing.await, Err(ErrorCode::NothingToStash));
}

/// In conflitto le due versioni restano nel file, lo stash resta nell'elenco e si può tornare indietro.
#[tokio::test]
async fn a_stash_that_conflicts_can_be_undone() {
    let bench = Bench::new(with_changes()).await;
    bench.call("stash.push", json!({ "message": null })).await;
    bench.test.write("file.txt", "a\nb\nc\nd\ne\nOTHER\n");
    bench.test.commit("Other");
    bench.test.write("unrelated.txt", "mine\n");
    let before = bench.picture();
    let stash = json!({ "stash": only_stash(&bench).await });

    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(outcome["kind"], "conflicts");
    let status = bench.call("repo.status", json!({})).await;
    assert_eq!(status["conflicted"][0]["path"], "file.txt");
    assert_eq!(status["paused"], Value::Null);
    assert_eq!(bench.test.git(&["stash", "list"]).lines().count(), 1);

    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

#[tokio::test]
async fn a_stash_never_overwrites_local_changes() {
    let bench = Bench::new(with_changes()).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = json!({ "stash": only_stash(&bench).await });
    for (file, content) in [("file.txt", "other\n"), ("folder/new.txt", "other\n")] {
        bench.test.write(file, content);
        let before = bench.picture();
        let outcome = bench.call("stash.pop", stash.clone()).await;
        assert_eq!(
            outcome,
            json!({ "kind": "blocked", "files": [file] }),
            "{file}"
        );
        assert_eq!(bench.picture(), before, "{file}");
        bench.call("discard.all", json!({})).await;
    }
}

#[tokio::test]
async fn a_branch_is_opened_in_another_folder_and_closed_again() {
    let test = TestRepository::with_commit();
    test.git(&["branch", "topic"]);
    let bench = Bench::new(test).await;
    let folder = bench.test.parent().join("topic folder");
    let folder = dunce::canonicalize(bench.test.parent())
        .unwrap()
        .join(folder.file_name().unwrap());
    let add = json!({ "folder": folder, "branch": { "kind": "local", "name": "topic" } });

    bench.call("worktree.add", add.clone()).await;
    assert!(folder.join("README.md").exists());
    let refused = bench.try_call("worktree.add", add.clone()).await;
    assert_eq!(refused, Err(ErrorCode::FolderNotEmpty));
    let elsewhere = json!({
        "folder": bench.test.parent().join("elsewhere"),
        "branch": { "kind": "local", "name": "topic" },
    });
    let refused = bench.try_call("worktree.add", elsewhere).await;
    assert_eq!(refused, Err(ErrorCode::BranchInUse));
    bench.call("undo.last", json!({})).await;
    assert!(!folder.exists());

    bench.call("worktree.add", add).await;
    std::fs::write(folder.join("mine.txt"), "mine\n").unwrap();
    let remove = json!({ "folder": folder });
    let refused = bench.try_call("worktree.remove", remove.clone()).await;
    assert_eq!(refused, Err(ErrorCode::WorkTreeHasChanges));
    std::fs::remove_file(folder.join("mine.txt")).unwrap();
    bench.call("worktree.remove", remove).await;
    assert!(!folder.exists());
    bench.call("undo.last", json!({})).await;
    assert!(folder.join("README.md").exists());

    // Cancellata a mano resta nell'elenco, finché non la si toglie anche da lì.
    std::fs::remove_dir_all(&folder).unwrap();
    let folders = || bench.test.git(&["worktree", "list"]).lines().count();
    assert_eq!(folders(), 2);
    bench
        .call("worktree.remove", json!({ "folder": folder }))
        .await;
    assert_eq!(folders(), 1);

    // La cartella aperta e quella principale non si eliminano da qui.
    let own = json!({ "folder": bench.test.work_tree() });
    let refused = bench.try_call("worktree.remove", own).await;
    assert_eq!(refused, Err(ErrorCode::PathNotFound));
}

/// Se una versione in stage non può tornarci, lo stash resta: è l'unico posto in cui si trova.
#[tokio::test]
async fn a_staged_version_that_cannot_come_back_stays_in_the_stash() {
    let test = with_topic();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nready to commit\n");
    test.git(&["add", "shared.txt"]);
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nan experiment\n");
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    bench.test.write("shared.txt", "a\nb\nc\nd\ne\nF\ng\nh\n");
    bench.test.commit("Near");
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, done(true));
    let staged = bench.test.git(&["show", "stash@{0}^2:shared.txt"]);
    assert!(staged.ends_with("ready to commit"), "{staged}");
}

/// Lo stash nasce sopra a un mio commit, che poi annullo dal terminale: le righe del commit sono solo nella cartella.
#[tokio::test]
async fn a_stash_does_not_take_away_a_commit_that_was_undone() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\n");
    test.commit("Second");
    test.write("shared.txt", "a\nCOMMITTED\nb\nc\nd\ne\nf\n");
    test.commit("Mine");
    let whole = "a\nCOMMITTED\nb\nc\nd\ne\nLATER\nf\n";
    test.write("shared.txt", whole);
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = json!({ "stash": only_stash(&bench).await });
    for operation in ["stash.apply", "stash.pop"] {
        // Prima lo riprende tenendolo, poi annulla il commit e lo riprende ancora.
        let outcome = bench.call(operation, stash.clone()).await;
        if operation == "stash.apply" {
            assert_eq!(outcome, done(false));
            bench.terminal(&["reset", "--quiet", "HEAD~1"]);
        } else {
            assert_eq!(outcome, blocked(&["shared.txt"]));
        }
        assert_eq!(bench.text("shared.txt").as_deref(), Some(whole));
        assert_eq!(bench.stashes(), 1);
    }
    // Registrate le modifiche, lo stash torna senza togliere nulla.
    bench.test.commit("Everything");
    bench.call("stash.pop", stash).await;
    let back = bench.text("shared.txt").unwrap();
    assert!(back.contains("COMMITTED"), "{back}");
    assert!(back.contains("LATER"), "{back}");
}

/// Come sopra, ma nello stash il file ha anche preso un altro nome: git ci unisce ciò che è cambiato con quello di
/// prima.
#[tokio::test]
async fn a_moved_file_in_a_stash_keeps_the_lines_of_a_commit_that_was_undone() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Second");
    test.write("shared.txt", "a\nCOMMITTED\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Mine");
    test.git(&["mv", "shared.txt", "moved.txt"]);
    let whole = "a\nCOMMITTED\nb\nc\nd\ne\nf\nLATER\ng\nh\n";
    test.write("moved.txt", whole);
    test.git(&["add", "moved.txt"]);
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = json!({ "stash": only_stash(&bench).await });
    let outcome = bench.call("stash.apply", stash.clone()).await;
    assert_eq!(outcome, done(false));
    bench.terminal(&["reset", "--quiet", "HEAD~1"]);
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(bench.text("moved.txt").as_deref(), Some(whole), "{outcome}");
    assert_eq!(outcome, blocked(&["moved.txt"]));
    assert_eq!(bench.stashes(), 1);
}
