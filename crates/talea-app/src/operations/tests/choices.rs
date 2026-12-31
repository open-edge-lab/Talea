//! Scelte sui file in conflitto, e ripensamenti.

use serde_json::json;
use talea_core::ErrorCode;

use super::bench::{Bench, merge_topic as merge, side, with_conflict};

/// Correzioni fatte a mano, scelta di una versione e ripensamento: non deve sparire nulla.
#[tokio::test]
async fn choices_can_be_changed_and_undone() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge("keep")).await;
    let path = json!({ "path": "shared.txt" });
    let markers = bench.try_call("conflict.resolve", path.clone()).await;
    assert_eq!(markers, Err(ErrorCode::ConflictMarkersLeft));

    bench.test.write("shared.txt", "by hand\n");
    let edited = bench.picture();
    bench
        .there_and_back("conflict.choose", side("theirs"))
        .await;
    bench.there_and_back("conflict.resolve", path.clone()).await;
    assert_eq!(bench.picture(), edited);

    bench.call("conflict.resolve", path.clone()).await;
    let status = bench.status().await;
    assert_eq!(status["resolved"][0]["resolution"], "edited");
    bench.call("conflict.reopen", path).await;
    let status = bench.status().await;
    assert_eq!(status["conflicted"][0]["conflict"], "both_modified");
    let content = String::from_utf8(bench.test.read("shared.txt").unwrap()).unwrap();
    assert!(content.contains("<<<<<<<") && content.contains("TOPIC"));
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.test.read("shared.txt").unwrap(), b"by hand\n");
    let other = json!({ "path": "README.md", "side": "ours" });
    let refused = bench.try_call("conflict.choose", other).await;
    assert_eq!(refused, Err(ErrorCode::FilesChanged));
}

/// Dove il file non c'è più annullare non toglie nulla, qualunque cosa si fosse scelta.
#[tokio::test]
async fn a_choice_can_be_undone_after_its_file_is_gone() {
    for version in ["ours", "theirs"] {
        let bench = Bench::new(with_conflict()).await;
        bench.call("merge.start", merge("keep")).await;
        bench.test.write("shared.txt", "by hand\n");
        let before = bench.picture();
        bench.call("conflict.choose", side(version)).await;
        std::fs::remove_file(bench.test.work_tree().join("shared.txt")).unwrap();
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.picture(), before, "{version}");
    }
}

/// Una parte ha eliminato il file, l'altra lo ha modificato.
#[tokio::test]
async fn a_deleted_file_can_stay_deleted_or_come_back() {
    let test = with_conflict();
    test.git(&["rm", "--quiet", "shared.txt"]);
    test.git(&["commit", "--quiet", "--message", "Drop"]);
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("keep")).await;
    let status = bench.status().await;
    assert_eq!(status["conflicted"][0]["conflict"], "deleted_by_us");
    for _ in 0..2 {
        bench.call("conflict.choose", side("ours")).await;
        assert!(bench.test.read("shared.txt").is_none());
        let resolved = &bench.status().await["resolved"][0];
        assert_eq!(resolved["resolution"], "ours");
        bench.call("conflict.choose", side("theirs")).await;
        let content = bench.test.read("shared.txt").unwrap();
        assert!(content.starts_with(b"TOPIC"));
        let resolved = &bench.status().await["resolved"][0];
        assert_eq!(resolved["resolution"], "theirs");
    }
    let path = json!({ "path": "shared.txt" });
    bench.call("conflict.choose", side("ours")).await;
    bench.call("conflict.reopen", path).await;
    let status = bench.status().await;
    assert_eq!(status["conflicted"][0]["conflict"], "deleted_by_us");
    assert!(bench.test.read("shared.txt").is_some());
}
