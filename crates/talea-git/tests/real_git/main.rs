//! Prove con il git installato su repository temporanei.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::panic, clippy::unwrap_used)]

mod commits;
mod differences;
mod discovery;
mod history;
mod inherited_environment;
mod installation;
mod references;
mod untrusted_repository;
mod work_tree_status;

use std::path::Path;

use talea_core::WorkTreeStatus;
use talea_git::{
    Git, GitError, GitInstallation, SearchEnvironment, discover_repository, read_status,
};
use talea_testkit::TestRepository;

async fn installed_git() -> Git {
    let installation = GitInstallation::find(&SearchEnvironment::from_process())
        .await
        .unwrap();
    Git::new(installation)
}

/// Riconosce il repository e ne legge lo stato, come fa l'applicazione.
async fn status_of(folder: &Path) -> Result<WorkTreeStatus, GitError> {
    let git = installed_git().await;
    let repository = discover_repository(&git, folder).await?;
    read_status(&git, &repository).await
}

/// Confronta due percorsi anche quando la cartella temporanea passa da un collegamento.
fn assert_same_folder(actual: &Path, expected: &Path) {
    let resolve = |path: &Path| std::fs::canonicalize(path).unwrap();
    assert_eq!(resolve(actual), resolve(expected));
}

fn write_hook(repository: &TestRepository, name: &str, script: &str) {
    let hook = format!(".git/hooks/{name}");
    repository.write(&hook, &format!("#!/bin/sh\n{script}\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let executable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(repository.work_tree().join(&hook), executable).unwrap();
    }
}
