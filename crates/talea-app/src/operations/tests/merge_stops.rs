//! Unioni che Talea fermava senza motivo, trovate da una revisione: dal terminale sarebbero riuscite.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, conflicts, done, merge_topic as merge, with_two_stories};

/// La stessa correzione è in entrambi i branch, e qui è cambiato anche altro nello stesso file.
fn with_the_same_fix() -> TestRepository {
    let test = with_two_stories();
    for branch in ["topic", "main"] {
        test.git(&["switch", "--quiet", branch]);
        test.write("fixed.txt", "fixed\nb\nc\n");
        test.commit("The same fix");
    }
    test.write("fixed.txt", "fixed\nb\nc\nMINE\n");
    test
}

#[tokio::test]
async fn a_file_that_is_the_same_in_both_branches_is_not_in_the_way() {
    for option in [None, Some("--assume-unchanged"), Some("--skip-worktree")] {
        let test = with_the_same_fix();
        if let Some(option) = option {
            test.git(&["update-index", option, "fixed.txt"]);
        }
        let bench = Bench::new(test).await;
        let outcome = bench.there_and_back("merge.start", merge("keep")).await;
        assert_eq!(outcome, done(false), "{option:?}");
        assert_eq!(bench.text("fixed.txt").unwrap(), "fixed\nb\nc\nMINE\n");
    }
}

#[tokio::test]
async fn an_empty_folder_where_nothing_arrives_is_not_in_the_way() {
    let test = with_two_stories();
    let place = test.work_tree().join("README.md");
    std::fs::remove_file(&place).unwrap();
    std::fs::create_dir(&place).unwrap();
    let bench = Bench::new(test).await;
    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome, done(false));
    assert!(place.is_dir());
}

/// Due storie estranee non si uniscono comunque: prima di dirlo non si mette da parte nulla.
#[tokio::test]
async fn unrelated_stories_are_refused_before_moving_anything() {
    let test = TestRepository::with_commit();
    test.git(&["switch", "--quiet", "--orphan", "topic"]);
    test.write("topic.txt", "topic\n");
    test.commit("Another story");
    test.git(&["switch", "--quiet", "main"]);
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    for local_changes in ["keep", "put_aside"] {
        let refused = bench.refused("merge.start", merge(local_changes)).await;
        assert_eq!(refused, ErrorCode::GitCommandFailed, "{local_changes}");
        assert_eq!(bench.stashes(), 0);
    }
}

/// Un altro programma non lascia nemmeno leggere un file nascosto, che l'unione non riguarda.
#[cfg(windows)]
#[tokio::test]
async fn a_hidden_file_that_cannot_be_read_is_not_in_the_way() {
    use std::os::windows::fs::OpenOptionsExt;

    let test = with_two_stories();
    test.git(&["update-index", "--assume-unchanged", "README.md"]);
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let mut options = std::fs::File::options();
    let place = bench.test.work_tree().join("README.md");
    let held = options.read(true).share_mode(0).open(place).unwrap();
    let outcome = bench.call("merge.start", merge("keep")).await;
    drop(held);
    assert_eq!(outcome, done(false));
}

/// Nel file in conflitto c'è il nome che l'utente conosce. Un tag che si chiama come il branch non deve prendere il suo
/// posto.
#[tokio::test]
async fn a_conflict_names_the_branch() {
    for has_tag in [false, true] {
        let test = with_two_stories();
        test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
        test.commit("Conflict");
        if has_tag {
            test.git(&["tag", "topic", "main~1"]);
        }
        let bench = Bench::new(test).await;
        let outcome = bench.call("merge.start", merge("keep")).await;
        assert_eq!(outcome, conflicts());
        let shown = bench.text("shared.txt").unwrap();
        assert!(shown.starts_with("<<<<<<< HEAD\nMAIN\n=======\nTOPIC\n>>>>>>> "));
        // Le versioni di git che non sanno calcolare un'unione da parte ci scrivono il commit.
        let has_name = bench.started("merge-tree").await > 0 && !has_tag;
        assert!(!has_name || shown.contains("\n>>>>>>> topic\n"), "{shown}");
        let commit_of = |name| bench.test.git(&["rev-parse", name]);
        assert_eq!(commit_of("MERGE_HEAD"), commit_of("refs/heads/topic"));
        bench.call("paused.abort", json!({})).await;
    }
}
