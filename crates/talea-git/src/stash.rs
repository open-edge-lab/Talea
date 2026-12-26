//! Modifiche messe da parte.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

use crate::error::GitError;
use crate::named_references::NamedReference;
use crate::rewrite::Rewrite;
use crate::runner::{Answer, ChangingGit, Git};

const COMMAND: &str = "stash";
const LATEST: &str = "refs/stash";

/// Mette da parte tutte le modifiche locali, anche ai file nuovi. Niente se non ce ne sono.
pub async fn push_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    message: Option<&str>,
) -> Result<Option<CommitId>, GitError> {
    let latest = async || {
        let name = LATEST.to_owned();
        NamedReference::read(git.reader(), repository, name).await
    };
    let before = latest().await?;
    let message = message.map(|message| format!("--message={message}"));
    let arguments = ["push", "--quiet", "--include-untracked"].map(str::to_owned);
    let arguments = arguments.into_iter().chain(message);
    git.change(repository, COMMAND, arguments).run().await?;
    let after = latest().await?;
    Ok(after.commit().filter(|_| after != before))
}

/// Rimette nella cartella di lavoro delle modifiche messe da parte, che restano comunque nell'elenco.
///
/// Se può rimette in stage ciò che lo era. Se no lo stage non cambia, ma il contenuto torna tutto.
pub async fn apply_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
) -> Result<Rewrite, GitError> {
    let stash = stash.to_string();
    let with_stage = ["apply", "--index", &stash].map(str::to_owned);
    let answer = git.change(repository, COMMAND, with_stage).answer().await?;
    if !answer.stderr.contains("Try without --index") {
        return read(answer);
    }
    let without_stage = ["apply", &stash].map(str::to_owned);
    read(
        git.change(repository, COMMAND, without_stage)
            .answer()
            .await?,
    )
}

fn read(answer: Answer) -> Result<Rewrite, GitError> {
    // Un file nuovo al posto di uno che ora esiste: git lo scrive solo così.
    let taken = answer.stderr.lines();
    let taken = taken.filter_map(|line| line.strip_suffix(" already exists, no checkout"));
    let files: Vec<_> = taken.map(str::to_owned).collect();
    if files.is_empty() {
        Rewrite::read(answer, COMMAND)
    } else {
        Ok(Rewrite::Blocked { files })
    }
}

/// Toglie delle modifiche dall'elenco. Git le indica per posizione, che cambia a ogni aggiunta.
pub async fn drop_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
) -> Result<(), GitError> {
    let list = list_stashes(git.reader(), repository).await?;
    let position = list.iter().position(|known| *known == stash);
    let position = position.ok_or_else(|| GitError::Outdated {
        reason: format!("{stash} is no longer among the stashes"),
    })?;
    let entry = format!("stash@{{{position}}}");
    let arguments = ["drop".to_owned(), "--quiet".to_owned(), entry];
    git.change(repository, COMMAND, arguments)
        .run()
        .await
        .map(drop)
}

/// Rimette nell'elenco delle modifiche che ne erano state tolte.
pub async fn store_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
    message: &str,
) -> Result<(), GitError> {
    let message = format!("--message={message}");
    let arguments = [
        "store".to_owned(),
        "--quiet".to_owned(),
        message,
        stash.to_string(),
    ];
    git.change(repository, COMMAND, arguments)
        .run()
        .await
        .map(drop)
}

/// Tutti gli stash, dal più recente.
pub async fn list_stashes(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<CommitId>, GitError> {
    // `git stash list` avvierebbe un altro git, e una lettura non può avviare nulla.
    const COMMAND: &str = "rev-list";
    let latest = NamedReference::read(git, repository, LATEST.to_owned()).await?;
    if !latest.exists() {
        return Ok(Vec::new());
    }
    let arguments = ["--walk-reflogs", LATEST, "--"];
    let output = git.reading(repository, COMMAND, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let stashes = output.lines().map(CommitId::parse);
    stashes
        .collect::<Option<_>>()
        .ok_or_else(|| GitError::InvalidOutput {
            command: COMMAND,
            reason: format!("unexpected answer {output:?}"),
        })
}

/// File che contiene, compresi quelli che allora erano nuovi.
pub async fn stash_files(
    git: &Git,
    repository: &RepositoryLayout,
    stash: CommitId,
) -> Result<BTreeSet<String>, GitError> {
    let arguments = [
        "show",
        "--include-untracked",
        "--name-only",
        "--no-renames",
        "--format=",
        "-z",
    ];
    let arguments = arguments.map(str::to_owned).into_iter();
    let arguments = arguments.chain([stash.to_string()]);
    let output = git.reading(repository, COMMAND, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}
