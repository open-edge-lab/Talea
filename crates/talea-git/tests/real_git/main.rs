//! Prove con il git installato su repository temporanei.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod authorship;
mod clearing;
mod commits;
mod conflict_parts;
mod differences;
mod discovery;
mod foreseen_merge;
mod history;
mod inherited_environment;
mod installation;
mod lines;
mod network;
mod new_commit;
mod paused;
mod programs;
mod references;
mod stage;
mod stashing;
mod untrusted_repository;
mod work_tree_status;

use std::path::Path;
use std::sync::Arc;

use talea_core::{CommitId, Head, Program, RepositoryLayout, WorkTreeStatus};
use talea_git::{
    ChangingGit, Consent, Git, GitError, GitInstallation, RepositoryPrograms, SearchEnvironment,
    discover_repository, read_status,
};
use talea_testkit::{TestRepository, write_script};

async fn installed_git() -> Git {
    let installation = GitInstallation::find(&SearchEnvironment::from_process())
        .await
        .unwrap();
    Git::new(installation)
}

/// Git isolato dalla configurazione del PC.
async fn isolated_git(test: &TestRepository) -> Git {
    let search = SearchEnvironment {
        variables: test.variables(),
        ..SearchEnvironment::from_process()
    };
    Git::new(GitInstallation::find(&search).await.unwrap())
}

/// Come se l'utente avesse approvato qualunque programma.
#[derive(Debug)]
struct Anything;

impl Consent for Anything {
    fn covers(&self, _: &[Program]) -> bool {
        true
    }
}

async fn changing_git(test: &TestRepository) -> (ChangingGit, RepositoryLayout) {
    let git = isolated_git(test).await;
    let layout = discover_repository(&git, test.work_tree()).await.unwrap();
    let programs = RepositoryPrograms::default();
    let git = git.for_changes(&layout, &programs, Arc::new(Anything));
    (git, layout)
}

/// Repository di prova con il git che lo modifica.
struct Workshop {
    test: TestRepository,
    git: ChangingGit,
    layout: RepositoryLayout,
}

impl Workshop {
    async fn new(test: TestRepository) -> Self {
        let (git, layout) = changing_git(&test).await;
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

/// Dove si trova il branch corrente, che è `main`.
fn head_of(test: &TestRepository) -> Head {
    Head::Branch {
        name: "main".to_owned(),
        commit: CommitId::parse(&test.git(&["rev-parse", "HEAD"])).unwrap(),
    }
}

/// Confronta due percorsi anche quando la cartella temporanea passa da un collegamento.
fn assert_same_folder(actual: &Path, expected: &Path) {
    let resolve = |path: &Path| std::fs::canonicalize(path).unwrap();
    assert_eq!(resolve(actual), resolve(expected));
}

fn write_hook(repository: &TestRepository, name: &str, script: &str) {
    let hooks = repository.work_tree().join(".git").join("hooks");
    write_script(&hooks.join(name), script);
}
