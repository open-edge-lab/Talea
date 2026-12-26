//! Stage e comportamento comune a tutti i comandi che modificano.

use std::time::Duration;

use talea_core::{ChangeKind, ChosenFiles, FileChange, RepositoryPath};
use talea_git::{GitError, stage_files, unstage_files};
use talea_testkit::TestRepository;

use super::Workshop;

pub fn chosen(names: &[&str]) -> ChosenFiles {
    let files = names
        .iter()
        .map(|name| RepositoryPath::parse(*name).unwrap());
    ChosenFiles::try_from(files.collect::<Vec<_>>()).unwrap()
}

fn change(path: &str, change: ChangeKind) -> FileChange {
    FileChange {
        path: path.to_owned(),
        change,
    }
}

#[tokio::test]
async fn only_the_chosen_files_are_staged_and_unstaged() {
    let test = TestRepository::with_commit();
    test.write("gone.txt", "gone\n");
    test.commit("Second commit");
    std::fs::remove_file(test.work_tree().join("gone.txt")).unwrap();
    test.write("README.md", "changed\n");
    // Per un modello questi nomi significherebbero altro.
    test.write("però [1].txt", "new\n");
    test.write("però 1.txt", "left out\n");
    let workshop = Workshop::new(test).await;

    let files = chosen(&["README.md", "gone.txt", "però [1].txt"]);
    stage_files(&workshop.git, &workshop.layout, &files)
        .await
        .unwrap();

    let status = workshop.status().await;
    let expected = [
        change("README.md", ChangeKind::Modified),
        change("gone.txt", ChangeKind::Deleted),
        change("però [1].txt", ChangeKind::Added),
    ];
    assert_eq!(status.staged, expected);
    assert_eq!(status.unstaged, []);
    assert_eq!(status.untracked, ["però 1.txt"]);

    let files = chosen(&["README.md", "però [1].txt"]);
    unstage_files(&workshop.git, &workshop.layout, &files)
        .await
        .unwrap();

    let status = workshop.status().await;
    assert_eq!(status.staged, [change("gone.txt", ChangeKind::Deleted)]);
    assert_eq!(status.unstaged, [change("README.md", ChangeKind::Modified)]);
    assert_eq!(status.untracked, ["però 1.txt", "però [1].txt"]);
    assert_eq!(workshop.test.read("README.md").unwrap(), b"changed\n");
}

#[tokio::test]
async fn repository_without_commits_can_be_staged_and_unstaged() {
    let test = TestRepository::unborn();
    test.write("a.txt", "a\n");
    let workshop = Workshop::new(test).await;
    let files = chosen(&["a.txt"]);

    stage_files(&workshop.git, &workshop.layout, &files)
        .await
        .unwrap();
    assert_eq!(
        workshop.status().await.staged,
        [change("a.txt", ChangeKind::Added)]
    );
    unstage_files(&workshop.git, &workshop.layout, &files)
        .await
        .unwrap();
    assert_eq!(workshop.status().await.untracked, ["a.txt"]);
}

#[tokio::test]
async fn a_file_that_disappeared_changes_nothing() {
    let test = TestRepository::with_commit();
    test.write("README.md", "changed\n");
    let workshop = Workshop::new(test).await;

    let files = chosen(&["README.md", "never-existed.txt"]);
    let staged = stage_files(&workshop.git, &workshop.layout, &files).await;

    assert!(matches!(staged, Err(GitError::Outdated { .. })));
    assert_eq!(workshop.status().await.staged, []);
}

/// Un altro programma sta scrivendo: di solito finisce subito, ma può anche aver lasciato il blocco.
#[tokio::test]
async fn a_busy_repository_is_waited_for_and_then_refused() {
    let test = TestRepository::with_commit();
    test.write("README.md", "changed\n");
    let lock = test.work_tree().join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let workshop = Workshop::new(test).await;
    let files = chosen(&["README.md"]);

    let release = async {
        tokio::time::sleep(Duration::from_millis(400)).await;
        std::fs::remove_file(&lock).unwrap();
    };
    let stage = stage_files(&workshop.git, &workshop.layout, &files);
    let (staged, ()) = tokio::join!(stage, release);
    staged.unwrap();
    assert_eq!(workshop.status().await.staged.len(), 1);

    std::fs::write(&lock, "").unwrap();
    let refused = unstage_files(&workshop.git, &workshop.layout, &files).await;
    assert!(matches!(refused, Err(GitError::Busy { .. })), "{refused:?}");
    assert!(lock.exists(), "the lock belongs to somebody else");
}
