//! File fuori da uno sparse checkout, ma presenti sul disco.

use serde_json::json;
use talea_testkit::TestRepository;

use super::bench::{Bench, done, with_topic};

/// Sparse checkout sulla cartella `in`. `out/file.txt` però è sul disco, con delle modifiche: git allora lo
/// mostra come tutti gli altri.
fn with_sparse_checkout() -> TestRepository {
    let test = with_topic();
    test.write("out/file.txt", "out\n");
    test.write("in/file.txt", "in\n");
    test.commit("Folders");
    test.git(&["switch", "--quiet", "--create", "other"]);
    test.write("other.txt", "other\n");
    test.commit("Other");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["sparse-checkout", "set", "in"]);
    test.write("out/file.txt", "an hour of work\n");
    test.write("in/file.txt", "in\nmine\n");
    test
}

#[tokio::test]
async fn switching_keeps_the_files_outside() {
    let bench = Bench::new(with_sparse_checkout()).await;
    let input = json!({ "name": "other", "localChanges": "put_aside" });
    let outcome = bench.there_and_back("branch.switch", input.clone()).await;
    assert_eq!(outcome, done(false));
    bench.call("branch.switch", input).await;
    let expected = " M in/file.txt\n M out/file.txt";
    let changes = bench.test.git(&["status", "--porcelain"]);
    assert_eq!(changes, expected);
    assert_eq!(bench.text("out/file.txt").unwrap(), "an hour of work\n");
}

/// Git li toglie proprio mentre dovrebbe rimetterli.
#[tokio::test]
async fn a_stash_gives_back_the_files_outside() {
    let bench = Bench::new(with_sparse_checkout()).await;
    let before = bench.picture();
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.picture(), before);
}

#[tokio::test]
async fn a_discard_of_files_outside_can_be_undone() {
    let bench = Bench::new(with_sparse_checkout()).await;
    bench.there_and_back("discard.all", json!({})).await;
}

#[tokio::test]
async fn a_reset_can_be_undone() {
    let test = TestRepository::with_commit();
    test.write("out/file.txt", "out\n");
    test.write("in/file.txt", "in\n");
    test.commit("Second");
    test.write("out/file.txt", "out again\n");
    test.write("in/file.txt", "in again\n");
    test.commit("Third");
    test.git(&["sparse-checkout", "set", "in"]);
    let target = test.git(&["rev-parse", "HEAD~1"]);
    let bench = Bench::new(test).await;
    for operation in ["branch.reset", "branch.reset_hard"] {
        let before = (bench.picture(), bench.test.git(&["status", "--porcelain"]));
        bench.call(operation, json!({ "commit": target })).await;
        bench.call("undo.last", json!({})).await;
        let after = (bench.picture(), bench.test.git(&["status", "--porcelain"]));
        assert_eq!(after, before, "{operation}");
    }
}
