//! Righe scelte in una differenza, con il ritorno indietro.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::Bench;

#[tokio::test]
async fn chosen_lines_are_staged_and_the_rest_discarded() {
    let test = TestRepository::with_commit();
    test.write("file.txt", "a\r\nb\r\nc\r\n");
    test.commit("Second");
    test.write("file.txt", "a\r\nB\r\nc\r\nd\r\n");
    let bench = Bench::new(test).await;
    let path = json!({ "path": "file.txt" });
    let version = async |operation: &str| {
        let difference = bench.call(operation, path.clone()).await;
        difference["version"].clone()
    };

    let input = json!({
        "path": "file.txt",
        "lines": { "removed": [2], "added": [2] },
        "version": version("diff.unstaged").await,
    });
    bench.call("stage.lines", input.clone()).await;
    assert_eq!(bench.test.git(&["show", ":file.txt"]), "a\r\nB\r\nc");
    // Le righe non sono più le stesse: la richiesta di prima non vale.
    let refused = bench.try_call("stage.lines", input).await;
    assert_eq!(refused, Err(ErrorCode::FilesChanged));

    let before = bench.picture();
    let input = json!({
        "path": "file.txt",
        "lines": { "removed": [], "added": [4] },
        "version": version("diff.unstaged").await,
    });
    bench.call("discard.lines", input).await;
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "M  file.txt");
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(
        undone["change"],
        json!({ "kind": "discard_lines", "lines": 1 })
    );
    assert_eq!(bench.picture(), before);

    let input = json!({
        "path": "file.txt",
        "previousPath": null,
        "lines": { "removed": [2], "added": [2] },
        "version": bench.call("diff.staged", json!({ "path": "file.txt", "previousPath": null })).await["version"],
    });
    bench.call("unstage.lines", input).await;
    assert_eq!(bench.test.git(&["status", "--porcelain"]), " M file.txt");
}

/// Di un file mai registrato, scartarne tutte le righe vuol dire metterlo nel cestino.
#[tokio::test]
async fn every_line_of_a_new_file_is_the_file_itself() {
    let test = TestRepository::with_commit();
    test.write("new.txt", "a\nb\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let difference = bench.call("diff.untracked", json!({ "path": "new.txt" }));
    let input = |added: &[usize], version| {
        let lines = json!({ "removed": [], "added": added });
        json!({ "path": "new.txt", "lines": lines, "version": version })
    };
    let version = difference.await["version"].clone();
    bench.call("discard.lines", input(&[1, 2], version)).await;
    assert!(bench.test.read("new.txt").is_none());
    assert!(bench.test.parent().join("trash/new.txt").exists());
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);

    let difference = bench.call("diff.untracked", json!({ "path": "new.txt" }));
    let version = difference.await["version"].clone();
    bench.call("discard.lines", input(&[1], version)).await;
    assert_eq!(bench.test.read("new.txt").unwrap(), b"b\n");
}
