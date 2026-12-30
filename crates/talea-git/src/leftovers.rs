//! Commit che un'operazione in pausa sta applicando, e quelli che durante la pausa ha creato l'utente.

use std::collections::{HashMap, HashSet};

use talea_core::{ChangeKind, CommitId, FileChange, RepositoryLayout};

use crate::commit::read_commit_files;
use crate::error::GitError;
use crate::runner::Git;
use crate::staged_file::read_entries;
use crate::steps::{OF_REBASE, OF_SERIES, read_list};

/// Vero se un rebase si è fermato su un commit che è già tutto nel branch, per lasciarlo correggere (`edit`).
pub async fn is_already_applied(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<bool, GitError> {
    if !repository.git_dir().join("rebase-merge/amend").exists() {
        return Ok(false);
    }
    // Git lo scrive anche quando va in conflitto un `fixup`, che invece nel branch non c'è ancora.
    for list in ["--unmerged", "--resolve-undo"] {
        if !read_entries(git, repository, list, &[]).await?.is_empty() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Commit su cui si è fermata una copia o un rebase, se non ha già finito di applicarlo.
pub async fn read_current(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<CommitId>, GitError> {
    for name in ["CHERRY_PICK_HEAD", "REBASE_HEAD"] {
        let commit = format!("{name}^{{commit}}");
        let reading = git.reading(repository, "rev-parse", ["--verify", "--quiet", &commit]);
        if let Ok(output) = reading.output().await {
            let is_applied = is_already_applied(git, repository).await?;
            let commit = CommitId::parse(String::from_utf8_lossy(&output).trim_end());
            return Ok(commit.filter(|_| !is_applied));
        }
    }
    Ok(None)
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

/// Commit fra cui si trova un rebase in pausa.
#[derive(Debug, Clone, Copy)]
pub struct Replayed {
    /// Dov'era il branch.
    pub start: CommitId,
    pub onto: CommitId,
    /// Dove si è arrivati.
    pub head: CommitId,
}

/// Quanti commit di un rebase in pausa ha creato l'utente: non sono copie di quelli di partenza.
pub async fn count_own_commits(
    git: &Git,
    repository: &RepositoryLayout,
    replayed: Replayed,
) -> Result<u64, GitError> {
    let Replayed { start, onto, head } = replayed;
    // Una copia si riconosce anche dal registro del rebase: risolvendo un conflitto diventa diversa.
    let mut copies = String::new();
    for name in ["rebase-merge/rewritten-list", "rebase-apply/rewritten"] {
        copies.extend(read_list(repository.git_dir(), name).await?);
    }
    let copies = copies.lines().filter_map(|line| {
        let mut commits = line.split(' ').map(CommitId::parse);
        let (original, copy) = (commits.next()??, commits.next()??);
        Some((copy, original))
    });
    // Di più commit uniti in uno (`fixup`) la copia è la stessa.
    let mut originals: HashMap<_, Vec<_>> = HashMap::new();
    for (copy, original) in copies {
        originals.entry(copy).or_default().push(original);
    }
    let (both, base) = (format!("{start}...{head}"), format!("^{onto}"));
    let options = ["--right-only", "--cherry-pick", "--no-merges"];
    let arguments = options
        .into_iter()
        .chain([both.as_str(), base.as_str(), "--"]);
    let output = git
        .reading(repository, "rev-list", arguments)
        .output()
        .await?;
    let output = String::from_utf8_lossy(&output);
    let mut own = 0;
    for commit in output.lines().filter_map(CommitId::parse) {
        let is_copy = match originals.get(&commit) {
            Some(originals) => !holds_more(git, repository, commit, originals).await?,
            None => commit == head && is_fixup(git, repository, head).await,
        };
        own += u64::from(!is_copy);
    }
    Ok(own)
}

/// Vero se nella copia di un commit c'è anche altro. Se l'utente mette in stage un file proprio mentre il rebase va
/// avanti, finisce lì, o in un commit che doveva essere saltato.
async fn holds_more(
    git: &Git,
    repository: &RepositoryLayout,
    copy: CommitId,
    originals: &[CommitId],
) -> Result<bool, GitError> {
    let copied = read_commit_files(git, repository, copy, None).await?;
    let mut known = HashSet::new();
    for original in originals {
        let files = read_commit_files(git, repository, *original, None).await?;
        known.extend(files.into_iter().map(|file| file.path));
    }
    let is_known = |file: &FileChange| known.contains(&file.path);
    // Un file che c'era già può solo avere un altro nome nella storia nuova. Ma se non ce n'è nessuno dei suoi conta
    // anche quello: avvisare per niente non toglie nulla.
    let mut added = copied.iter().filter(|it| it.change == ChangeKind::Added);
    let has_none = !copied.is_empty() && !copied.iter().any(is_known);
    Ok(has_none || added.any(|file| !is_known(file)))
}

/// Vero se un commit lo ha creato il rebase, che ci sta ancora unendo altri (`fixup`, `squash`): nel registro
/// comparirà solo alla fine. L'autore e la data sono quelli del primo.
async fn is_fixup(git: &Git, repository: &RepositoryLayout, commit: CommitId) -> bool {
    let pending = read_list(repository.git_dir(), "rebase-merge/rewritten-pending").await;
    let pending = pending.ok().flatten().unwrap_or_default();
    // Quel file può averlo scritto chiunque: solo il nome di un commit arriva a git, che potrebbe non trovarlo.
    let Some(first) = pending.lines().next().and_then(CommitId::parse) else {
        return false;
    };
    let (first, commit) = (first.to_string(), commit.to_string());
    let format = "--format=%an%x00%ae%x00%at";
    let arguments = [
        "--no-walk",
        "--no-commit-header",
        format,
        &first,
        &commit,
        "--",
    ];
    let reading = git.reading(repository, "rev-list", arguments);
    let Ok(output) = reading.output().await else {
        return false;
    };
    let output = String::from_utf8_lossy(&output);
    let mut authors = output.lines();
    authors.next() == authors.next()
}
