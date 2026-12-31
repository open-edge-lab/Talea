//! Talea può essere avviato da un hook, che riceve `GIT_DIR` e altre variabili simili.

use std::path::PathBuf;
use std::process::Command;

use talea_core::{ConflictContent, RepositoryPath};
use talea_git::{discover_repository, read_conflict_content};
use talea_testkit::TestRepository;

use super::{assert_same_folder, installed_git};

const FOLDER_VARIABLE: &str = "TALEA_TEST_WORK_TREE";

/// Le variabili d'ambiente valgono per tutto il processo: la prova gira in uno a parte.
fn run_apart(test: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    let test = format!("inherited_environment::{test}");
    command.args(["--ignored", "--exact", &test]);
    command
}

#[test]
fn variables_of_another_repository_are_ignored() {
    let current = TestRepository::in_folder("current");
    let other = TestRepository::in_folder("other");

    let status = run_apart("current_repository_is_used")
        .env(FOLDER_VARIABLE, current.work_tree())
        .env("GIT_DIR", other.work_tree().join(".git"))
        .env("GIT_WORK_TREE", other.work_tree())
        .status()
        .unwrap();

    assert!(status.success());
}

#[tokio::test]
#[ignore = "started by variables_of_another_repository_are_ignored"]
async fn current_repository_is_used() {
    let folder = PathBuf::from(std::env::var_os(FOLDER_VARIABLE).unwrap());
    let repository = discover_repository(&installed_git().await, &folder)
        .await
        .unwrap();
    assert_same_folder(repository.root(), &folder);
}

/// Quante righe mostrare intorno a una differenza lo può dire una variabile, che prevale su ciò che chiede Talea.
#[test]
fn a_conflict_is_divided_in_the_same_parts() {
    let mut command = run_apart("three_parts_are_found");
    let status = command.env("GIT_DIFF_OPTS", "--unified=9").status();
    assert!(status.unwrap().success());
}

#[tokio::test]
#[ignore = "started by a_conflict_is_divided_in_the_same_parts"]
async fn three_parts_are_found() {
    const NAME: &str = "file.txt";
    let version = |who: &str| format!("{who} 1\na\nb\nc\nd\n{who} 2\n");
    let test = TestRepository::with_commit();
    test.write(NAME, &version("base"));
    test.commit("Base");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write(NAME, &version("topic"));
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write(NAME, &version("main"));
    test.commit("Main");
    test.git_expecting_failure(&["merge", "topic"]);
    let git = installed_git().await;
    let layout = discover_repository(&git, test.work_tree()).await.unwrap();
    let path = RepositoryPath::parse(NAME).unwrap();
    let content = read_conflict_content(&git, &layout, &path).await.unwrap();
    let ConflictContent::Text { parts, .. } = content else {
        panic!("{content:?} is not text");
    };
    assert_eq!(parts.len(), 3, "{parts:?}");
}
