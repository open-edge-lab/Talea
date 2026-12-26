//! Ricerca del git installato.

use std::path::PathBuf;
use std::process::Command;

use talea_git::{GitError, GitInstallation, GitVersion, SearchEnvironment};
use talea_testkit::TestRepository;

use super::write_hook;

#[tokio::test]
async fn installed_git_is_found_and_recent_enough() {
    let installation = GitInstallation::find(&SearchEnvironment::from_process())
        .await
        .unwrap();
    assert!(installation.version() >= GitVersion::MINIMUM);
}

#[tokio::test]
async fn missing_git_reports_where_it_was_searched() {
    let empty = tempfile::tempdir().unwrap();
    let environment = SearchEnvironment {
        explicit: None,
        path: empty.path().into(),
        known_folders: Vec::new(),
        variables: Vec::new(),
    };
    let error = GitInstallation::find(&environment).await.unwrap_err();
    assert!(matches!(error, GitError::NotFound { searched } if searched.len() == 1));
}

/// Un'app grafica può ricevere un PATH senza le cartelle degli strumenti di git.
#[tokio::test]
async fn hooks_run_even_with_a_minimal_path() {
    let found = which_git();
    let environment = SearchEnvironment {
        explicit: None,
        path: found.parent().unwrap().into(),
        known_folders: Vec::new(),
        variables: Vec::new(),
    };
    let installation = GitInstallation::find(&environment).await.unwrap();
    let repository = TestRepository::with_commit();
    write_hook(&repository, "pre-commit", "echo hook-was-here >&2; exit 7");

    let output = Command::new(installation.executable())
        .args(["hook", "run", "pre-commit"])
        .current_dir(repository.work_tree())
        .env("PATH", installation.path())
        .output()
        .unwrap();

    let message = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(7), "{message}");
    assert!(message.contains("hook-was-here"), "{message}");
}

fn which_git() -> PathBuf {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
        .unwrap()
}
