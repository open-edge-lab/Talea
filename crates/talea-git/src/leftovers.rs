//! Commit che un'operazione in pausa sta applicando.

use talea_core::{CommitId, RepositoryLayout};

use crate::runner::Git;
use crate::steps::{OF_REBASE, OF_SERIES, read_list};

/// Commit su cui si è fermata una copia o un rebase, se non ha già finito di applicarlo.
pub async fn read_current(git: &Git, repository: &RepositoryLayout) -> Option<CommitId> {
    // Fermo su un commit da modificare (`edit`): è già tutto nel branch.
    let is_applied = repository.git_dir().join("rebase-merge/amend").exists();
    for name in ["CHERRY_PICK_HEAD", "REBASE_HEAD"] {
        let commit = format!("{name}^{{commit}}");
        let reading = git.reading(repository, "rev-parse", ["--verify", "--quiet", &commit]);
        if let Ok(output) = reading.output().await {
            let commit = CommitId::parse(String::from_utf8_lossy(&output).trim_end());
            return commit.filter(|_| !is_applied);
        }
    }
    None
}

/// Commit che un'operazione in pausa stava applicando, o sta per riprovare.
pub async fn read_incoming(git: &Git, repository: &RepositoryLayout) -> Option<CommitId> {
    let mut named = Vec::new();
    for todo in [OF_REBASE, OF_SERIES] {
        let todo = read_list(repository.git_dir(), todo).await;
        let todo = todo.ok().flatten().unwrap_or_default();
        let picks = todo.lines().filter_map(|line| {
            let mut words = line.split_whitespace();
            let command = words.next()?;
            let commit = words.next()?;
            let is_commit = commit.bytes().all(|byte| byte.is_ascii_hexdigit());
            (is_commit && !matches!(command, "exec" | "x")).then(|| commit.to_owned())
        });
        named.extend(picks.take(1));
    }
    let special = ["CHERRY_PICK_HEAD", "REBASE_HEAD"].map(str::to_owned);
    for name in named.into_iter().chain(special) {
        let commit = format!("{name}^{{commit}}");
        let reading = git.reading(repository, "rev-parse", ["--verify", "--quiet", &commit]);
        let Ok(output) = reading.output().await else {
            continue;
        };
        if let Some(commit) = CommitId::parse(String::from_utf8_lossy(&output).trim_end()) {
            return Some(commit);
        }
    }
    None
}
