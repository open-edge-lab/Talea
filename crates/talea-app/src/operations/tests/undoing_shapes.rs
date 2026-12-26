//! Annulla nei casi insoliti: file diventati cartelle, conflitti già risolti, più passi di fila.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, conflicts, done, merge_topic as merge, side, with_conflict, with_topic, with_two_stories,
};
use super::trust::switch_to_topic;

/// Un file è diventato una cartella, con dentro un file nuovo.
fn with_file_turned_into_a_folder() -> TestRepository {
    let test = with_two_stories();
    test.write("notes", "a file\n");
    test.commit("Notes");
    std::fs::remove_file(test.work_tree().join("notes")).unwrap();
    test.write("notes/monday.txt", "monday\n");
    test
}

#[tokio::test]
async fn a_stash_with_a_file_turned_into_a_folder() {
    let bench = Bench::new(with_file_turned_into_a_folder()).await;
    let push = json!({ "message": null });
    bench.there_and_back("stash.push", push).await;
}

#[tokio::test]
async fn a_merge_with_a_file_turned_into_a_folder() {
    let bench = Bench::new(with_file_turned_into_a_folder()).await;
    let outcome = bench
        .there_and_back("merge.start", merge("put_aside"))
        .await;
    assert_eq!(outcome, done(false));
}

/// Al contrario: una cartella è diventata un file.
#[tokio::test]
async fn a_stash_with_a_folder_turned_into_a_file() {
    let test = TestRepository::with_commit();
    test.write("notes/monday.txt", "monday\n");
    test.commit("Notes");
    std::fs::remove_dir_all(test.work_tree().join("notes")).unwrap();
    test.write("notes", "a file\n");
    let bench = Bench::new(test).await;
    let push = json!({ "message": null });
    bench.there_and_back("stash.push", push).await;
}

/// Due richieste di annullare, per un doppio clic: la seconda riguarda ciò che l'utente non ha ancora
/// visto.
#[tokio::test]
async fn two_clicks_undo_one_step() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    for name in ["one.txt", "two.txt"] {
        bench.test.write(name, "x\n");
        let input = json!({ "message": name, "files": [name] });
        bench.call("commit.create", input).await;
    }
    let (first, second) = tokio::join!(
        bench.try_call("undo.last", json!({})),
        bench.try_call("undo.last", json!({}))
    );
    // Quale arrivi prima non conta.
    let refused = [first, second].into_iter().filter_map(Result::err);
    let refused: Vec<_> = refused.collect();
    assert_eq!(refused, [ErrorCode::UndoNotPossible]);
    assert_eq!(bench.subjects(), "one.txt, First commit");
}

/// Annulla, cambia dal terminale, annulla ancora; e un ritorno dopo un riavvio.
#[tokio::test]
async fn a_change_from_the_terminal_stops_it() {
    let bench = Bench::new(with_topic()).await;
    let switch = json!({ "name": "topic", "localChanges": "keep" });
    bench.call("branch.switch", switch).await;
    bench.test.write("new.txt", "new\n");
    let commit = json!({ "message": "New", "files": ["new.txt"] });
    bench.call("commit.create", commit).await;
    bench.call("undo.last", json!({})).await;
    // Dal terminale lo stesso commit, rifatto con un altro contenuto.
    bench.test.write("new.txt", "better\n");
    bench.test.commit("Better");
    let refused = bench.try_call("undo.last", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::UndoNotPossible));
    assert_eq!(bench.text("new.txt").unwrap(), "better\n");
    let bench = bench.restarted().await;
    assert_eq!(bench.next_undo().await, Value::Null);
}

/// Un conflitto risolto, poi si annulla la ripresa dello stash: tutto torna com'era.
#[tokio::test]
async fn choices_are_undone_before_the_stash_below() {
    let test = with_topic();
    test.write("shared.txt", "MINE\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let switch = json!({ "name": "topic", "localChanges": "keep" });
    bench.call("branch.switch", switch).await;
    let before = bench.picture();
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    let popped = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(popped, conflicts());
    bench.call("conflict.choose", side("ours")).await;
    bench.call("undo.last", json!({})).await;
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.stashes(), 1);
}

/// Ogni passo riporta esattamente a com'era prima, anche se fra le modifiche ce n'è di messe da parte.
#[tokio::test]
async fn several_operations_and_as_many_undos() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    test.write("new.txt", "new\n");
    let topic = test.git(&["rev-parse", "topic"]);
    let main = test.git(&["rev-parse", "main"]);
    let bench = Bench::new(test).await;
    let mut pictures = vec![bench.picture()];
    let steps = [
        ("merge.start", merge("put_aside")),
        (
            "commit.revert",
            json!({ "commit": main, "localChanges": "put_aside" }),
        ),
        ("branch.switch", switch_to_topic("put_aside")),
        (
            "commit.cherry_pick",
            json!({ "commit": main, "localChanges": "put_aside" }),
        ),
        ("stash.push", json!({ "message": null })),
        ("branch.reset_hard", json!({ "commit": topic })),
        (
            "branch.create",
            json!({ "name": "x", "start": main, "switch": "put_aside" }),
        ),
    ];
    for (name, input) in steps.clone() {
        bench.call(name, input).await;
        pictures.push(bench.picture());
    }
    for (name, _) in steps.iter().rev() {
        pictures.pop();
        bench.call("undo.last", json!({})).await;
        assert_eq!(Some(&bench.picture()), pictures.last(), "undoing {name}");
    }
}

/// Un rebase dell'intera storia, dalla radice, cominciato dal terminale.
#[tokio::test]
async fn a_rebase_from_the_first_commit() {
    for end in ["paused.abort", "paused.continue"] {
        let test = TestRepository::with_commit();
        test.write("README.md", "first\nsecond\n");
        test.commit("Second");
        test.git(&["switch", "--quiet", "--orphan", "topic"]);
        test.write("README.md", "other history\n");
        test.write("other.txt", "other\n");
        test.commit("Other history");
        test.git(&["switch", "--quiet", "main"]);
        let bench = Bench::new(test).await;
        let before = bench.picture();
        bench.terminal(&["rebase", "--root", "--onto", "topic"]);
        let path = json!({ "path": "README.md", "side": "theirs" });
        bench.call("conflict.choose", path).await;
        bench.call(end, json!({})).await;
        while bench.status().await["paused"] != Value::Null {
            if bench.status().await["conflicted"] != json!([]) {
                let path = json!({ "path": "README.md", "side": "theirs" });
                bench.call("conflict.choose", path).await;
            }
            bench.call(end, json!({})).await;
        }
        if end == "paused.continue" {
            bench.call("undo.last", json!({})).await;
        }
        assert_eq!(bench.picture(), before, "{end}");
    }
}

/// Commit creati senza branch: passando altrove nessuno li indica più.
#[tokio::test]
async fn commits_without_a_branch_are_mentioned() {
    let bench = Bench::new(with_topic()).await;
    let head = bench.test.git(&["rev-parse", "HEAD"]);
    let detach = json!({ "commit": head, "localChanges": "keep" });
    bench.call("head.detach", detach).await;
    bench.test.write("new.txt", "a day of work\n");
    let commit = json!({ "message": "Work", "files": ["new.txt"] });
    bench.call("commit.create", commit).await;
    let switch = || switch_to_topic("keep");
    let outcome = bench.there_and_back("branch.switch", switch()).await;
    assert_eq!(outcome["strayCommits"], 1);
    // Con un branch non è più solo.
    bench.test.git(&["branch", "work"]);
    let outcome = bench.call("branch.switch", switch()).await;
    assert_eq!(outcome, done(false));
}

/// Mentre un'unione è in pausa con del lavoro da parte, in un'altra cartella si usano gli stash.
#[tokio::test]
async fn stashes_of_another_folder_are_not_confused() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let folder = bench.test.parent().join("other");
    let folder = folder.to_str().unwrap().to_owned();
    bench
        .test
        .git(&["worktree", "add", "--quiet", "-b", "other", &folder, "main"]);
    bench
        .call("stash.push", json!({ "message": "Older" }))
        .await;
    bench.test.write("README.md", "mine again\n");
    assert_eq!(
        bench.call("merge.start", merge("put_aside")).await,
        conflicts()
    );
    // Nell'altra cartella: due stash nuovi, e uno vecchio che se ne va.
    for text in ["one\n", "two\n"] {
        std::fs::write(format!("{folder}/README.md"), text).unwrap();
        bench.test.git(&["-C", &folder, "stash", "push", "--quiet"]);
    }
    bench
        .test
        .git(&["-C", &folder, "stash", "drop", "--quiet", "stash@{3}"]);
    bench.call("conflict.choose", side("ours")).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.text("README.md").unwrap(), "mine again\n");
    assert_eq!(bench.stashes(), 2);
    assert_eq!(bench.call("waiting.read", json!({})).await, Value::Null);
}
