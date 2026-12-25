//! Lettura di branch, tag, modifiche messe da parte e cartelle di lavoro.

use std::path::Path;

use talea_core::{Head, References};
use talea_git::{discover_repository, read_references};
use talea_testkit::TestRepository;

use super::{assert_same_folder, installed_git};

async fn references_in(folder: &Path) -> References {
    let git = installed_git().await;
    let repository = discover_repository(&git, folder).await.unwrap();
    read_references(&git, &repository).await.unwrap()
}

#[tokio::test]
async fn branches_know_what_they_follow() {
    let test = TestRepository::with_commit();
    test.git(&["branch", "feature/però"]);
    test.git(&["clone", "--quiet", ".", "copy"]);
    test.git(&[
        "-C",
        "copy",
        "branch",
        "--track",
        "feature/però",
        "origin/feature/però",
    ]);
    test.git(&["-C", "copy", "branch", "alone"]);

    let references = references_in(&test.work_tree().join("copy")).await;

    let local: Vec<_> = references
        .branches
        .iter()
        .map(|branch| (branch.name.as_str(), branch.upstream.as_deref()))
        .collect();
    assert_eq!(
        local,
        [
            ("alone", None),
            ("feature/però", Some("origin/feature/però")),
            ("main", Some("origin/main")),
        ]
    );
    // `origin/HEAD` non compare: è solo un altro nome di `origin/main`.
    let remote: Vec<_> = references
        .remote_branches
        .iter()
        .map(|branch| (branch.remote.as_str(), branch.name.as_str()))
        .collect();
    assert_eq!(remote, [("origin", "feature/però"), ("origin", "main")]);
}

#[tokio::test]
async fn tags_point_to_the_commit_behind_them() {
    let test = TestRepository::with_commit();
    test.git(&["tag", "simple"]);
    test.git(&["tag", "--annotate", "--message", "First", "annotated"]);
    test.git(&["tag", "file", "HEAD:README.md"]);
    let commit = test.git(&["rev-parse", "HEAD"]);

    let tags = references_in(test.work_tree()).await.tags;

    let names: Vec<_> = tags.iter().map(|tag| tag.name.as_str()).collect();
    assert_eq!(names, ["annotated", "simple"]);
    assert!(tags.iter().all(|tag| tag.commit.to_string() == commit));
}

#[tokio::test]
async fn head_can_be_a_branch_a_commit_or_a_branch_to_be_born() {
    let test = TestRepository::with_commit();
    let head = references_in(test.work_tree()).await.head;
    assert!(matches!(head, Head::Branch { name, .. } if name == "main"));

    test.git(&["checkout", "--quiet", "--detach"]);
    let head = references_in(test.work_tree()).await.head;
    let commit = test.git(&["rev-parse", "HEAD"]);
    assert!(matches!(head, Head::Detached { commit: found } if found.to_string() == commit));

    let head = references_in(TestRepository::unborn().work_tree())
        .await
        .head;
    assert!(matches!(head, Head::Unborn { name } if name == "main"));
}

#[tokio::test]
async fn stashes_remember_where_they_were_made() {
    let test = TestRepository::with_commit();
    let base = test.git(&["rev-parse", "HEAD"]);
    for message in ["Older", "Newer, però 🌱"] {
        test.write("README.md", message);
        test.git(&["stash", "push", "--quiet", "--message", message]);
    }

    let stashes = references_in(test.work_tree()).await.stashes;

    let messages: Vec<_> = stashes.iter().map(|stash| stash.message.as_str()).collect();
    assert_eq!(messages, ["On main: Newer, però 🌱", "On main: Older"]);
    assert!(stashes.iter().all(|stash| stash.base.to_string() == base));
}

#[tokio::test]
async fn linked_work_trees_are_listed_from_any_of_them() {
    let test = TestRepository::with_commit();
    let linked = test.parent().join("con spazio");
    let path = linked.to_str().unwrap();
    test.git(&["worktree", "add", "--quiet", "-b", "side", path]);

    let work_trees = references_in(&linked).await.work_trees;

    let branches: Vec<_> = work_trees
        .iter()
        .map(|work_tree| (work_tree.branch.as_deref(), work_tree.is_current))
        .collect();
    assert_eq!(branches, [(Some("main"), false), (Some("side"), true)]);
    assert_same_folder(&work_trees[0].path, test.work_tree());
}

#[tokio::test]
async fn the_only_work_tree_is_not_listed() {
    let test = TestRepository::with_commit();

    let before = references_in(test.work_tree()).await.work_trees;
    // Resta così se qualcuno elimina a mano l'ultima cartella collegata.
    std::fs::create_dir(test.work_tree().join(".git/worktrees")).unwrap();
    let after = references_in(test.work_tree()).await.work_trees;

    assert_eq!((before, after), (Vec::new(), Vec::new()));
}
