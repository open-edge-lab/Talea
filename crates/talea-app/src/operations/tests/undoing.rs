//! Annulla quando nel frattempo è cambiato qualcosa: si rifiuta, ma non dimentica.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, conflicts, merge_topic as merge, rebase_topic as rebase, side, with_conflict,
};

/// La scelta su un conflitto vale finché quel conflitto esiste: rimetterlo in un repository che è andato
/// avanti lo lascerebbe in uno stato da cui non si esce.
#[tokio::test]
async fn a_choice_is_forgotten_when_the_operation_ends_elsewhere() {
    for end in [["merge", "--abort"], ["commit", "--no-edit"]] {
        let bench = Bench::new(with_conflict()).await;
        bench.call("merge.start", merge("keep")).await;
        bench.call("conflict.choose", side("theirs")).await;
        assert_eq!(bench.next_undo().await, "conflict_resolved");
        bench.terminal(&end);
        let before = bench.picture();
        assert_eq!(bench.next_undo().await, Value::Null, "{end:?}");
        let refused = bench.try_call("undo.last", json!({})).await;
        assert_eq!(refused, Err(ErrorCode::NothingToUndo));
        assert_eq!(bench.picture(), before);
    }
}

/// Lo stesso quando un rebase passa al commit successivo. I passi più vecchi restano.
#[tokio::test]
async fn a_choice_is_forgotten_at_the_next_commit_of_a_rebase() {
    let test = with_conflict();
    test.write("shared.txt", "MAIN AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Main again");
    test.git(&["branch", "other"]);
    let bench = Bench::new(test).await;
    let rename = json!({ "name": "other", "newName": "renamed" });
    bench.call("branch.rename", rename).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, conflicts());
    assert_eq!(bench.next_undo().await, "branch_renamed");
    let refused = bench.try_call("undo.last", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::OperationPaused));
    bench.call("paused.abort", json!({})).await;
    bench.call("undo.last", json!({})).await;
    assert_eq!(
        bench.test.git(&["branch", "--list", "other"]).trim(),
        "other"
    );
}

/// Una modifica fatta fra una scelta e l'altra non le nasconde.
#[tokio::test]
async fn choices_are_forgotten_even_below_other_changes() {
    let bench = Bench::new(with_conflict()).await;
    let head = bench.test.git(&["rev-parse", "HEAD"]);
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    let tag = json!({ "name": "v1", "commit": head, "message": null });
    bench.call("tag.create", tag).await;
    bench.call("paused.abort", json!({})).await;
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.next_undo().await, Value::Null);
    assert_eq!(bench.status().await["conflicted"], json!([]));
}

/// Un file tenuto chiuso a chiave da un altro programma, come Word o un antivirus, è un ostacolo di un
/// momento.
#[cfg(windows)]
#[tokio::test]
async fn an_undo_can_be_tried_again() {
    use std::os::windows::fs::OpenOptionsExt;

    let test = TestRepository::with_commit();
    test.write("README.md", "mine\n");
    test.write("other.txt", "other\n");
    let bench = Bench::new(test).await;
    for name in ["other.txt", "README.md"] {
        bench
            .call("discard.files", json!({ "files": [name] }))
            .await;
    }
    let mut options = std::fs::File::options();
    let options = options.read(true).write(true).share_mode(0);
    let locked = options
        .open(bench.test.work_tree().join("README.md"))
        .unwrap();
    bench.try_call("undo.last", json!({})).await.unwrap_err();
    drop(locked);
    for (name, content) in [("README.md", "mine\n"), ("other.txt", "other\n")] {
        assert_eq!(bench.next_undo().await, "discard");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.text(name).unwrap(), content);
    }
}

/// Dopo una correzione a mano la scelta non si annulla più, ma il commit di prima sì.
#[tokio::test]
async fn a_refused_choice_does_not_forget_older_changes() {
    let bench = Bench::new(with_conflict()).await;
    bench.test.write("new.txt", "new\n");
    let commit = json!({ "message": "New", "files": ["new.txt"] });
    bench.call("commit.create", commit).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("ours")).await;
    bench.test.write("shared.txt", "corrected in the editor\n");
    let refused = bench.try_call("undo.last", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::UndoNotPossible));
    assert_eq!(
        bench.text("shared.txt").unwrap(),
        "corrected in the editor\n"
    );
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.next_undo().await, "commit");
    bench.call("undo.last", json!({})).await;
}

/// Un file nuovo, o una modifica altrove, non impediscono di annullare un'unione: restano dove sono.
#[tokio::test]
async fn work_elsewhere_does_not_prevent_an_undo() {
    for local_changes in ["keep", "put_aside"] {
        let test = with_conflict();
        test.write("README.md", "mine\n");
        test.write("other.txt", "other\n");
        test.git(&["add", "other.txt"]);
        test.git(&["commit", "--quiet", "--message", "Other", "--", "other.txt"]);
        let bench = Bench::new(test).await;
        let subjects = bench.subjects();
        bench.call("merge.start", merge(local_changes)).await;
        bench.call("conflict.choose", side("ours")).await;
        bench.call("paused.continue", json!({})).await;
        bench.test.write("notes.txt", "a new file\n");
        bench.test.write("other.txt", "changed later\n");
        bench
            .call("stage.files", json!({ "files": ["other.txt"] }))
            .await;
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.subjects(), subjects, "{local_changes}");
        for (name, content) in [
            ("README.md", "mine\n"),
            ("notes.txt", "a new file\n"),
            ("other.txt", "changed later\n"),
        ] {
            assert_eq!(bench.text(name).unwrap(), content, "{local_changes}");
        }
        assert_eq!(
            bench.test.git(&["diff", "--cached", "--name-only"]),
            "other.txt"
        );
        assert_eq!(bench.stashes(), 0);
    }
}

/// Se però si è continuato a lavorare sulle stesse modifiche, tornare indietro le cancellerebbe.
#[tokio::test]
async fn newer_work_on_the_same_files_prevents_an_undo() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("put_aside")).await;
    bench.call("conflict.choose", side("ours")).await;
    bench.call("paused.continue", json!({})).await;
    bench.test.write("README.md", "mine, and more\n");
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::UndoNotPossible);
    bench.test.write("README.md", "mine\n");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
}
