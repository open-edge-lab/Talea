//! Pause in cui l'operazione ha rinominato dei file: tornando indietro non sono modifiche dell'utente.

use serde_json::json;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, abandoned, conflicts, done, merge_topic as merge, rebase_topic as rebase, with_conflict,
};
use super::waiting::stashed;

/// Come `with_conflict`, ma il commit di `branch` rinomina anche un file. Si comincia da `main`.
fn with_a_rename(branch: &str, from: &str, to: &str) -> TestRepository {
    let test = with_conflict();
    test.git(&["switch", "--quiet", branch]);
    // In due passi: per Windows un nome con altre maiuscole è lo stesso.
    test.git(&["mv", from, "moving"]);
    test.git(&["mv", "moving", to]);
    test.git(&["commit", "--quiet", "--amend", "--no-edit"]);
    test.git(&["switch", "--quiet", "main"]);
    test
}

/// `README.md` diventa un altro file, oppure cambia solo le maiuscole.
const NEW_NAMES: [&str; 2] = ["guide.md", "readme.md"];

#[tokio::test]
async fn a_merge_goes_back() {
    for name in NEW_NAMES {
        let bench = Bench::new(with_a_rename("topic", "README.md", name)).await;
        let before = bench.picture();
        assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
        assert_eq!(
            bench.call("paused.abort", json!({})).await,
            abandoned(false)
        );
        assert_eq!(bench.picture(), before, "{name}");
    }
}

#[tokio::test]
async fn a_copy_goes_back_or_is_skipped() {
    for name in NEW_NAMES {
        for end in ["paused.abort", "paused.skip"] {
            let test = with_a_rename("topic", "README.md", name);
            let topic = test.git(&["rev-parse", "topic"]);
            let bench = Bench::new(test).await;
            let before = bench.picture();
            let copy = json!({ "commit": topic, "localChanges": "keep" });
            assert_eq!(bench.call("commit.cherry_pick", copy).await, conflicts());
            bench.call(end, json!({})).await;
            assert_eq!(bench.picture(), before, "{name}, {end}");
        }
    }
}

/// Un rebase rimette tutto: ciò che ha rinominato lui non va messo da parte.
#[tokio::test]
async fn a_rebase_goes_back() {
    for name in NEW_NAMES {
        let bench = Bench::new(with_a_rename("main", "README.md", name)).await;
        let before = bench.picture();
        let outcome = bench.call("rebase.start", rebase("keep")).await;
        assert_eq!(outcome, conflicts());
        assert_eq!(
            bench.call("paused.abort", json!({})).await,
            abandoned(false)
        );
        assert_eq!(bench.picture(), before, "{name}");
    }
}

#[tokio::test]
async fn a_rebase_goes_back_with_the_work_of_the_user() {
    let test = with_a_rename("main", "README.md", "guide.md");
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.test.write("topic.txt", "an hour of work\n");
    bench.test.write("notes.txt", "an hour of work\n");
    let outcome = bench.call("paused.abort", json!({})).await;
    // `topic.txt` c'è solo nell'altro branch: resta da parte. `notes.txt` non dà fastidio a nessuno.
    assert_eq!(outcome, abandoned(true));
    assert_eq!(stashed(&bench, "topic.txt"), "an hour of work");
    assert_eq!(
        bench.text("notes.txt").as_deref(),
        Some("an hour of work\n")
    );
    assert_eq!(bench.text("README.md"), None);
    assert_eq!(bench.text("guide.md").as_deref(), Some("first\n"));
}

#[tokio::test]
async fn a_renaming_commit_can_be_skipped_in_a_rebase() {
    for name in NEW_NAMES {
        let bench = Bench::new(with_a_rename("main", "README.md", name)).await;
        bench.call("rebase.start", rebase("keep")).await;
        assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
        assert_eq!(bench.subjects(), "Topic, Second, First commit");
        let files = bench.test.git(&["status", "--porcelain"]);
        assert_eq!(files, "", "{name}");
        assert_eq!(bench.text("README.md").as_deref(), Some("first\n"));
    }
}
