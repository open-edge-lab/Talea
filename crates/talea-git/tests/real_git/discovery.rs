//! Riconoscimento del repository a partire da una cartella.

use talea_core::{Head, RepositoryLayout};
use talea_git::{GitError, discover_repository, read_status};
use talea_testkit::TestRepository;

use super::{assert_same_folder, installed_git};

#[tokio::test]
async fn repository_is_found_from_a_subfolder() {
    let test = TestRepository::with_commit();
    test.write("src/deep/file.txt", "content");

    let repository =
        discover_repository(&installed_git().await, &test.work_tree().join("src/deep"))
            .await
            .unwrap();

    assert_same_folder(repository.root(), test.work_tree());
}

#[tokio::test]
async fn folder_names_can_contain_spaces_accents_and_emoji() {
    for name in ["with space", "però così", "ramo 🌱"] {
        let test = TestRepository::in_folder(name);
        let repository = discover_repository(&installed_git().await, test.work_tree())
            .await
            .unwrap();
        assert_same_folder(repository.root(), test.work_tree());
    }
}

#[tokio::test]
async fn linked_work_trees_share_the_common_folder() {
    let test = TestRepository::with_commit();
    let linked = test.parent().join("linked");
    test.git(&[
        "worktree",
        "add",
        "--quiet",
        "-b",
        "side",
        linked.to_str().unwrap(),
    ]);
    let git = installed_git().await;

    let main = discover_repository(&git, test.work_tree()).await.unwrap();
    let side = discover_repository(&git, &linked).await.unwrap();

    assert_ne!(main.root(), side.root());
    assert_same_folder(main.common_dir(), side.common_dir());
    assert_same_folder(side.root(), &linked);
    let status = read_status(&git, &side).await.unwrap();
    assert!(matches!(status.head, Head::Branch { name, .. } if name == "side"));
}

#[tokio::test]
async fn bare_repository_has_no_work_tree() {
    let test = TestRepository::with_commit();
    let bare = test.parent().join("copy.git");
    test.git(&["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()]);

    let repository = discover_repository(&installed_git().await, &bare)
        .await
        .unwrap();

    assert!(matches!(repository, RepositoryLayout::Bare { .. }));
    assert_same_folder(repository.root(), &bare);
}

#[tokio::test]
async fn ordinary_folder_is_not_a_repository() {
    let folder = tempfile::tempdir().unwrap();
    let error = discover_repository(&installed_git().await, folder.path())
        .await
        .unwrap_err();
    assert!(
        matches!(error, GitError::NotARepository { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn git_folder_itself_is_not_a_work_tree() {
    let test = TestRepository::with_commit();
    let error = discover_repository(&installed_git().await, &test.work_tree().join(".git"))
        .await
        .unwrap_err();
    assert!(
        matches!(error, GitError::WithoutWorkTree { .. }),
        "{error:?}"
    );
}
