//! Prove con il git installato su repository temporanei.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod commits;
mod differences;
mod discovery;
mod history;
mod inherited_environment;
mod installation;
mod lines;
mod new_commit;
mod paused;
mod programs;
mod references;
mod stage;
mod untrusted_repository;
mod work_tree_status;

use std::path::Path;

use talea_core::{RepositoryLayout, WorkTreeStatus};
use talea_git::{
    ChangingGit, Git, GitError, GitInstallation, SearchEnvironment, discover_repository,
    read_status,
};
use talea_testkit::TestRepository;

async fn installed_git() -> Git {
    let installation = GitInstallation::find(&SearchEnvironment::from_process())
        .await
        .unwrap();
    Git::new(installation)
}

/// Repository di prova con il git che lo modifica, isolato dalla configurazione del PC.
struct Workshop {
    test: TestRepository,
    git: ChangingGit,
    layout: RepositoryLayout,
}

impl Workshop {
    async fn new(test: TestRepository) -> Self {
        let search = SearchEnvironment {
            variables: test.variables(),
            ..SearchEnvironment::from_process()
        };
        let git = Git::new(GitInstallation::find(&search).await.unwrap());
        let layout = discover_repository(&git, test.work_tree()).await.unwrap();
        let git = git.for_changes();
        Self { test, git, layout }
    }

    async fn status(&self) -> WorkTreeStatus {
        read_status(self.git.reader(), &self.layout).await.unwrap()
    }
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
