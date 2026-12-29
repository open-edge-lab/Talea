//! Lettura della storia.

use talea_core::CommitId;
use talea_core::history::LoggedCommit;
use talea_git::{GitError, discover_repository, read_history};
use talea_testkit::TestRepository;

use super::installed_git;

async fn history_of(
    test: &TestRepository,
    folder: &str,
    tips: &[&str],
    known: &[&str],
) -> Result<Vec<LoggedCommit>, GitError> {
    let git = installed_git().await;
    let repository = discover_repository(&git, &test.work_tree().join(folder)).await?;
    let ids = |names: &[&str]| -> Vec<_> {
        let commits = names
            .iter()
            .map(|name| test.git(&["-C", folder, "rev-parse", name]));
        commits.map(|id| CommitId::parse(&id).unwrap()).collect()
    };
    let mut commits = Vec::new();
    read_history(&git, &repository, &ids(tips), &ids(known), |part| {
        commits.extend(part);
    })
    .await?;
    Ok(commits)
}

fn subjects(commits: &[LoggedCommit]) -> Vec<&str> {
    commits.iter().map(|commit| &*commit.subject).collect()
}

#[tokio::test]
async fn merges_name_all_their_parents() {
    let test = TestRepository::unborn();
    test.write("README.md", "first\n");
    test.commit_at("First commit", 100);
    test.git(&["checkout", "--quiet", "-b", "side"]);
    test.write("side.txt", "side");
    test.commit_at("Perché così 🌱\n\nIl corpo non compare nell'elenco.", 200);
    test.git(&["checkout", "--quiet", "main"]);
    test.git(&["merge", "--quiet", "--no-ff", "--message", "Join", "side"]);

    let commits = history_of(&test, ".", &["main"], &[]).await.unwrap();

    assert_eq!(
        subjects(&commits),
        ["Join", "Perché così 🌱", "First commit"]
    );
    let [merge, side, root] = commits.as_slice() else {
        panic!("three commits expected");
    };
    assert_eq!(merge.parents, [root.id, side.id]);
    assert_eq!(root.parents, []);
    assert_eq!(&*side.author.name, "Test User");
    assert_eq!(&*side.author.email, "test@example.com");
}

#[tokio::test]
async fn known_commits_are_not_read_again() {
    let test = TestRepository::with_commit();
    test.git(&["tag", "known"]);
    test.write("new.txt", "new");
    test.commit("New commit");

    let commits = history_of(&test, ".", &["main"], &["known"]).await.unwrap();

    assert_eq!(subjects(&commits), ["New commit"]);
}

/// Un clone può contenere solo gli ultimi commit.
#[tokio::test]
async fn shallow_clone_starts_where_its_history_was_cut() {
    let test = TestRepository::with_commit();
    test.write("new.txt", "new");
    test.commit("Last commit");
    let source = format!("file://{}", test.work_tree().display());
    test.git(&["clone", "--quiet", "--depth", "1", &source, "shallow"]);

    let commits = history_of(&test, "shallow", &["HEAD"], &[]).await.unwrap();

    assert_eq!(subjects(&commits), ["Last commit"]);
    assert_eq!(commits[0].parents, []);
}

#[tokio::test]
async fn repository_without_commits_has_an_empty_history() {
    let test = TestRepository::unborn();
    assert_eq!(history_of(&test, ".", &[], &[]).await.unwrap(), []);
}
