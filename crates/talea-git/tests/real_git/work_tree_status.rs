//! Lettura dello stato della cartella di lavoro.

use std::path::Path;
use std::process::Command;

use talea_core::{ChangeKind, ConflictKind, Head, Upstream};
use talea_testkit::TestRepository;

use super::status_of;

#[tokio::test]
async fn new_repository_is_unborn_and_clean() {
    let test = TestRepository::unborn();
    let status = status_of(test.work_tree()).await.unwrap();

    assert_eq!(
        status.head,
        Head::Unborn {
            name: "main".into()
        }
    );
    assert!(status.staged.is_empty() && status.unstaged.is_empty());
    assert!(status.untracked.is_empty() && status.conflicted.is_empty());
    assert_eq!(status.upstream, None);
}

#[tokio::test]
async fn changes_are_split_between_stage_and_work_tree() {
    let test = TestRepository::with_commit();
    test.write("to delete.txt", "bye");
    test.write(
        "to rename.txt",
        "a long enough content to be recognized as the same file\n",
    );
    test.commit("More files");
    test.write("README.md", "second\n");
    test.git(&["add", "README.md"]);
    test.write("README.md", "third\n");
    test.git(&["rm", "--quiet", "to delete.txt"]);
    test.git(&["mv", "to rename.txt", "rinominato è 🌱.txt"]);
    test.write("nuova cartella/file.txt", "new");

    let status = status_of(test.work_tree()).await.unwrap();

    let staged: Vec<_> = status
        .staged
        .iter()
        .map(|file| (file.path.as_str(), &file.change))
        .collect();
    assert_eq!(
        staged,
        [
            ("README.md", &ChangeKind::Modified),
            (
                "rinominato è 🌱.txt",
                &ChangeKind::Renamed {
                    from: "to rename.txt".into()
                }
            ),
            ("to delete.txt", &ChangeKind::Deleted),
        ]
    );
    assert_eq!(status.unstaged.len(), 1);
    assert_eq!(status.unstaged[0].path, "README.md");
    assert_eq!(status.untracked, ["nuova cartella/file.txt"]);
}

#[tokio::test]
async fn conflicts_of_a_merge_are_listed() {
    let test = TestRepository::with_commit();
    test.git(&["switch", "--quiet", "-c", "side"]);
    test.write("README.md", "theirs\n");
    test.commit("Their change");
    test.git(&["switch", "--quiet", "main"]);
    test.write("README.md", "ours\n");
    test.commit("Our change");
    test.git_expecting_failure(&["merge", "side"]);

    let status = status_of(test.work_tree()).await.unwrap();

    assert_eq!(status.conflicted.len(), 1);
    assert_eq!(status.conflicted[0].path, "README.md");
    assert_eq!(status.conflicted[0].conflict, ConflictKind::BothModified);
}

#[tokio::test]
async fn detached_head_and_stash_are_reported() {
    let test = TestRepository::with_commit();
    let commit = test.git(&["rev-parse", "HEAD"]);
    test.write("README.md", "to stash\n");
    test.git(&["stash", "--quiet"]);
    test.git(&["checkout", "--quiet", "--detach"]);

    let status = status_of(test.work_tree()).await.unwrap();

    assert!(
        matches!(&status.head, Head::Detached { commit: found } if found.to_string() == commit)
    );
    assert_eq!(status.stash_count, 1);
}

#[tokio::test]
async fn distance_from_the_followed_branch_is_reported() {
    let origin = TestRepository::with_commit();
    let clone = origin.parent().join("clone");
    origin.git(&["clone", "--quiet", ".", clone.to_str().unwrap()]);
    origin.write("README.md", "newer\n");
    origin.commit("Ahead of the clone");
    run_git(&clone, &["fetch", "--quiet"]);

    let status = status_of(&clone).await.unwrap();
    assert_eq!(
        status.upstream,
        Some(Upstream::Tracked {
            name: "origin/main".into(),
            ahead: 0,
            behind: 1
        })
    );

    run_git(&clone, &["update-ref", "-d", "refs/remotes/origin/main"]);
    let status = status_of(&clone).await.unwrap();
    assert_eq!(
        status.upstream,
        Some(Upstream::Gone {
            name: "origin/main".into()
        })
    );
}

fn run_git(directory: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .current_dir(directory)
        .args(arguments)
        .status()
        .unwrap();
    assert!(status.success(), "git {arguments:?}");
}
