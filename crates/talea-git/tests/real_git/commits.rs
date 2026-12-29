//! Lettura di un singolo commit.

use talea_core::{ChangeKind, ChangedLines, CommitDetails, CommitId, FileChange, LineCount};
use talea_git::{
    count_unreachable, discover_repository, read_absent, read_commit, read_commit_files,
    read_commit_line_counts, read_common_commits_of,
};
use talea_testkit::TestRepository;

use super::installed_git;

type Changes = (CommitDetails, Vec<FileChange>, Vec<LineCount>);

async fn read(test: &TestRepository, name: &str) -> Changes {
    let git = installed_git().await;
    let repository = discover_repository(&git, test.work_tree()).await.unwrap();
    let commit = CommitId::parse(&test.git(&["rev-parse", name])).unwrap();
    tokio::try_join!(
        read_commit(&git, &repository, commit),
        read_commit_files(&git, &repository, commit, None),
        read_commit_line_counts(&git, &repository, commit, None),
    )
    .unwrap()
}

fn summary(changes: &[FileChange]) -> Vec<(&str, &ChangeKind)> {
    changes
        .iter()
        .map(|file| (file.path.as_str(), &file.change))
        .collect()
}

#[tokio::test]
async fn message_and_people_are_complete() {
    let test = TestRepository::with_commit();
    test.write("new.txt", "new");
    test.git(&["add", "--all"]);
    let message = "Perché così 🌱\n\nPrimo paragrafo.\n\n- uno\n- due";
    let author = "Zoë <zoe@example.com>";
    test.git(&[
        "commit",
        "--quiet",
        "--author",
        author,
        "--message",
        message,
    ]);

    let (commit, ..) = read(&test, "HEAD").await;

    assert_eq!(commit.subject, "Perché così 🌱");
    assert_eq!(commit.body, "Primo paragrafo.\n\n- uno\n- due");
    assert_eq!(commit.author.name, "Zoë");
    assert_eq!(commit.author.email, "zoe@example.com");
    assert_eq!(commit.committer.name, "Test User");
    assert_eq!(commit.parents.len(), 1);
}

#[tokio::test]
async fn every_kind_of_change_is_recognised() {
    let test = TestRepository::with_commit();
    let content = "a line long enough to be recognised after the rename\n".repeat(5);
    test.write("cartella/vecchio nome.txt", &content);
    test.write("gone.txt", "gone\n");
    test.commit("Files to change");
    test.git(&["mv", "cartella/vecchio nome.txt", "cartella/nuovo è 🌱.txt"]);
    test.git(&["rm", "--quiet", "gone.txt"]);
    test.write("README.md", "first\nsecond\n");
    test.write("image.png", "\u{0}\u{1}");
    test.commit("Every kind");

    let (_, files, counts) = read(&test, "HEAD").await;

    let from = "cartella/vecchio nome.txt".to_owned();
    assert_eq!(
        summary(&files),
        [
            ("README.md", &ChangeKind::Modified),
            ("cartella/nuovo è 🌱.txt", &ChangeKind::Renamed { from }),
            ("gone.txt", &ChangeKind::Deleted),
            ("image.png", &ChangeKind::Added),
        ]
    );
    let counts: Vec<_> = counts
        .iter()
        .map(|count| (count.path.as_str(), count.lines))
        .collect();
    let lines = |added, removed| Some(ChangedLines { added, removed });
    assert_eq!(
        counts,
        [
            ("README.md", lines(1, 0)),
            ("cartella/nuovo è 🌱.txt", lines(0, 0)),
            ("gone.txt", lines(0, 1)),
            ("image.png", None),
        ]
    );
}

#[tokio::test]
async fn first_commit_adds_everything_and_a_merge_what_it_brings_in() {
    let test = TestRepository::with_commit();
    let (commit, files, _) = read(&test, "HEAD").await;
    assert_eq!(commit.parents, []);
    assert_eq!(summary(&files), [("README.md", &ChangeKind::Added)]);

    test.git(&["checkout", "--quiet", "-b", "side"]);
    test.write("side.txt", "side");
    test.commit("Side");
    test.git(&["checkout", "--quiet", "main"]);
    test.write("main.txt", "main");
    test.commit("Main");
    test.git(&["merge", "--quiet", "--no-ff", "--no-edit", "side"]);
    let (commit, files, _) = read(&test, "HEAD").await;
    assert_eq!(commit.parents.len(), 2);
    assert_eq!(summary(&files), [("side.txt", &ChangeKind::Added)]);
}

/// Un riferimento che non porta a nulla, come dopo un guasto del disco, non impedisce di contare i commit che si stanno
/// lasciando indietro.
#[tokio::test]
async fn a_broken_reference_does_not_hide_stray_commits() {
    let test = TestRepository::with_commit();
    test.git(&["switch", "--quiet", "--detach"]);
    test.write("new.txt", "a day of work");
    test.commit("Work");
    let work = CommitId::parse(&test.git(&["rev-parse", "HEAD"])).unwrap();
    test.git(&["switch", "--quiet", "main"]);
    let broken = test.work_tree().join(".git/refs/tags/broken");
    std::fs::write(broken, "12".repeat(20)).unwrap();

    let git = installed_git().await;
    let repository = discover_repository(&git, test.work_tree()).await.unwrap();
    let stray = count_unreachable(&git, &repository, work).await;

    assert_eq!(stray.unwrap(), 1);
}

/// Ciò che porta un branch si guarda da dove è nato, non dal suo ultimo commit.
#[tokio::test]
async fn a_commit_is_compared_with_any_other() {
    let test = TestRepository::with_commit();
    let first = test.git(&["rev-parse", "HEAD"]);
    test.write("one.txt", "one\n");
    test.commit("One");
    test.write("two.txt", "two\n");
    test.commit("Two");
    let git = installed_git().await;
    let repository = discover_repository(&git, test.work_tree()).await.unwrap();
    let last = CommitId::parse(&test.git(&["rev-parse", "HEAD"])).unwrap();
    let since = CommitId::parse(&first);
    let files = read_commit_files(&git, &repository, last, since).await;
    let files = files.unwrap();
    let names: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(names, ["one.txt", "two.txt"]);
    let counts = read_commit_line_counts(&git, &repository, last, since).await;
    assert_eq!(counts.unwrap().len(), 2);
    // Al contrario, è ciò che manca.
    let back = read_commit_files(&git, &repository, since.unwrap(), Some(last)).await;
    let back = back.unwrap();
    assert!(back.iter().all(|file| file.change == ChangeKind::Deleted));

    let common = read_common_commits_of(&git, &repository, since.unwrap(), last).await;
    assert_eq!(common.unwrap(), [since.unwrap()]);
    let elsewhere = CommitId::parse(&"1".repeat(40)).unwrap();
    let absent = read_absent(&git, &repository, &[last, elsewhere, since.unwrap()]).await;
    assert_eq!(absent.unwrap(), [elsewhere]);
}
