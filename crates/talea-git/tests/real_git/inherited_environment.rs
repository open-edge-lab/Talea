//! Talea può essere avviato da un hook, che riceve `GIT_DIR` e altre variabili simili.

use std::path::PathBuf;
use std::process::Command;

use talea_git::discover_repository;
use talea_testkit::TestRepository;

use super::{assert_same_folder, installed_git};

const FOLDER_VARIABLE: &str = "TALEA_TEST_WORK_TREE";

#[test]
fn variables_of_another_repository_are_ignored() {
    let current = TestRepository::in_folder("current");
    let other = TestRepository::in_folder("other");

    // Le variabili d'ambiente valgono per tutto il processo: il controllo gira in uno a parte.
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "inherited_environment::current_repository_is_used",
        ])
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
