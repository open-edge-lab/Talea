//! Scarti che riguardano solo una parte di ciò che si è scelto.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

#[cfg(windows)]
use super::bench::with_topic;
use super::bench::{Bench, conflicts, merge_topic as merge, with_conflict, with_two_stories};

/// File vuoto ma "grande", che non occupa spazio sul disco.
fn large_file(test: &TestRepository, name: &str) {
    let file = std::fs::File::create(test.work_tree().join(name)).unwrap();
    file.set_len(101 * 1024 * 1024).unwrap();
}

/// Un file nuovo molto grande non si copia, ma le modifiche agli altri devono poter tornare.
#[tokio::test]
async fn changes_beside_a_large_new_file_can_come_back() {
    let test = TestRepository::with_commit();
    test.write("README.md", "a day of work\n");
    test.write("staged.txt", "only in the stage\n");
    test.git(&["add", "staged.txt"]);
    large_file(&test, "video.bin");
    let bench = Bench::new(test).await;
    bench.call("discard.all", json!({})).await;
    assert_eq!(bench.text("README.md").unwrap(), "first\n");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("README.md").unwrap(), "a day of work\n");
    // Quelli nuovi si riprendono dal cestino.
    for name in ["staged.txt", "video.bin"] {
        assert_eq!(bench.text(name), None);
        let discarded = bench.test.parent().join("trash").join(name);
        assert!(discarded.exists(), "{name}");
    }
}

/// L'avviso "Modifiche scartate [Annulla]" chiede `undo.last`: deve riguardare lo scarto.
#[tokio::test]
async fn undo_after_a_large_discard_is_about_the_discard() {
    let test = TestRepository::with_commit();
    test.write("one.txt", "one\n");
    let bench = Bench::new(test).await;
    let commit = json!({ "message": "Precious commit", "files": ["one.txt"] });
    bench.call("commit.create", commit).await;
    bench.test.write("README.md", "a day of work\n");
    large_file(&bench.test, "video.bin");
    bench.call("discard.all", json!({})).await;
    assert_eq!(bench.next_undo().await, "discard");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.subjects(), "Precious commit, First commit");
    assert_eq!(bench.text("README.md").unwrap(), "a day of work\n");
}

/// Un file grande in stage, e uno aperto in un altro programma: il ritorno del branch non riesce.
#[cfg(windows)]
#[tokio::test]
async fn a_failed_hard_reset_gives_the_work_back() {
    let test = with_topic();
    test.write("README.md", "a day of work\n");
    large_file(&test, "video.bin");
    test.git(&["add", "video.bin"]);
    let target = test.git(&["rev-parse", "HEAD~1"]);
    let bench = Bench::new(test).await;
    let held = bench.hold("shared.txt");
    let input = json!({ "commit": target });
    let refused = bench.try_call("branch.reset_hard", input).await;
    drop(held);
    assert_eq!(refused, Err(ErrorCode::FileNotWritable));
    assert_eq!(bench.text("README.md").unwrap(), "a day of work\n");
}

/// Lo scarto non riesce: il file grande, che non ha una copia, non deve essere già nel cestino.
#[cfg(windows)]
#[tokio::test]
async fn a_failed_discard_leaves_a_large_new_file_there() {
    let test = with_topic();
    test.write("shared.txt", "a day of work\n");
    test.write("small.txt", "small\n");
    large_file(&test, "video.bin");
    let bench = Bench::new(test).await;
    let before = bench.test.git(&["status", "--porcelain"]);
    let held = bench.hold("shared.txt");
    let refused = bench.try_call("discard.all", json!({})).await;
    drop(held);
    assert_eq!(refused, Err(ErrorCode::FileNotWritable));
    assert_eq!(bench.test.git(&["status", "--porcelain"]), before);
    assert_eq!(bench.text("shared.txt").unwrap(), "a day of work\n");
    assert_eq!(bench.trashed(), "");
}

/// Un submodule fermo su un altro commit: le sue modifiche si scartano da lì.
#[tokio::test]
async fn a_submodule_is_not_discarded() {
    let test = with_two_stories();
    test.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "--quiet",
        "add",
        "./",
        "module",
    ]);
    test.commit("Submodule");
    test.git(&["-C", "module", "checkout", "--quiet", "HEAD~1"]);
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let module = json!({ "files": ["module"] });
    let refused = bench.try_call("discard.files", module).await;
    assert_eq!(refused, Err(ErrorCode::FileObstructed));
    // Insieme ad altri file resta nell'elenco, e gli altri si scartano.
    let both = json!({ "files": ["README.md", "module"] });
    bench.call("discard.files", both).await;
    let left = bench.test.git(&["status", "--porcelain"]);
    assert_eq!(left.trim(), "M module");
}

/// Durante una pausa si scarta un file per sbaglio: l'avviso propone Annulla.
#[tokio::test]
async fn a_discard_during_a_pause_can_be_undone() {
    let bench = Bench::new(with_conflict()).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    bench.test.write("README.md", "an hour of work\n");
    bench
        .call("discard.files", json!({ "files": ["README.md"] }))
        .await;
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("README.md").unwrap(), "an hour of work\n");
}

/// Per git mettere in stage un file che mostra ancora le due versioni vuol dire che è risolto.
#[tokio::test]
async fn staging_does_not_settle_a_conflict() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge("keep")).await;
    let files = json!({ "files": ["shared.txt", "topic.txt"] });
    let refused = bench.try_call("stage.files", files).await;
    assert_eq!(refused, Err(ErrorCode::ConflictMarkersLeft));
    let refused = bench.try_call("paused.continue", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::ConflictsLeft));
}
