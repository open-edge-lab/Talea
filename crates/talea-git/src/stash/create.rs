//! Creazione di uno stash, un passo alla volta.
//!
//! `git stash push` alla fine riporta tutto all'ultimo commit: anche i file di cui gli si è chiesto di
//! ignorare le modifiche (`git update-index --assume-unchanged`), che andrebbero persi. Per trovare le
//! modifiche entra inoltre nei repository che si trovano in questo, e avvia i loro programmi. Qui si
//! registra solo ciò che è indicato, e nella cartella di lavoro non cambia nulla.

mod trees;

use std::path::Path;

use talea_core::{CommitId, Head, RepositoryLayout, RepositoryPath};
use tokio::sync::OnceCell;

use self::trees::{Trees, parse};
use super::store_stash;
use crate::commit::read_commit;
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::ChangingGit;
use crate::staged_file::StagedFiles;

/// Modifiche da mettere da parte.
#[derive(Debug)]
pub struct StashContent {
    /// Da dove partono: serve un commit.
    pub head: Head,
    /// Ciò che è in stage, dei file che git conosce. Manca se lo stage è come l'ultimo commit.
    pub staged: Option<StagedFiles>,
    /// Gli stessi file, compresi quelli che nella cartella di lavoro non ci sono più.
    pub tracked: Vec<RepositoryPath>,
    /// File che git non conosce ancora.
    pub new: Vec<RepositoryPath>,
}

/// Aggiunge uno stash all'elenco. Stage e file di lavoro restano come sono.
pub async fn create_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    content: &StashContent,
    message: Option<&str>,
) -> Result<CommitId, GitError> {
    let (stash, message) = prepare_stash(git, repository, content, message).await?;
    store_stash(git, repository, stash, &message).await?;
    Ok(stash)
}

/// Come [`create_stash`], ma nell'elenco lo deve ancora mettere [`store_stash`], con il messaggio che accompagna il
/// commit.
pub async fn prepare_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    content: &StashContent,
    message: Option<&str>,
) -> Result<(CommitId, String), GitError> {
    let base = content.head.commit().ok_or_else(|| GitError::Outdated {
        reason: "there is no commit to start from".to_owned(),
    })?;
    let folder = tempfile::tempdir().map_err(|error| GitError::file(Path::new("."), error))?;
    let trees = Trees { git, repository };
    let commits = Commits { git, repository };
    let branch = match &content.head {
        Head::Branch { name, .. } | Head::Unborn { name } => name,
        Head::Detached { .. } => "(no branch)",
    };
    // Serve a tutti, ma si legge una volta sola.
    let title = OnceCell::new();
    let title = async || {
        let reading = title.get_or_try_init(async || {
            let subject = read_commit(git.reader(), repository, base).await?.subject;
            let start = &base.to_string()[..7];
            Ok::<_, GitError>(format!("{branch}: {start} {subject}"))
        });
        reading.await
    };
    let commit_stage = async |tree: String| {
        let message = format!("index on {}", title().await?);
        commits.create(&tree, &[base], &message).await
    };
    // Le parti che non hanno nulla in comune si preparano insieme: costano la metà del tempo.
    let tracked = async {
        let stage = folder.path().join("tracked");
        if let Some(staged) = &content.staged {
            let staged = trees.of_stage(staged, base, &stage).await?;
            tokio::try_join!(commit_stage(staged), trees.with(&content.tracked, &stage))
        } else {
            let staged = format!("{base}^{{tree}}");
            let work = trees.of_work(&content.tracked, base, folder.path());
            tokio::try_join!(commit_stage(staged), work)
        }
    };
    let new = async {
        if content.new.is_empty() {
            return Ok(None);
        }
        let new = trees.with(&content.new, &folder.path().join("new")).await?;
        let message = format!("untracked files on {}", title().await?);
        commits.create(&new, &[], &message).await.map(Some)
    };
    let ((staged, all), new) = tokio::try_join!(tracked, new)?;
    let parents: Vec<_> = [base, staged].into_iter().chain(new).collect();
    let message = match message {
        Some(message) => format!("On {branch}: {message}"),
        None => format!("WIP on {}", title().await?),
    };
    let stash = commits.create(&all, &parents, &message).await?;
    Ok((stash, message))
}

struct Commits<'a> {
    git: &'a ChangingGit,
    repository: &'a RepositoryLayout,
}

impl Commits<'_> {
    async fn create(
        &self,
        tree: &str,
        parents: &[CommitId],
        message: &str,
    ) -> Result<CommitId, GitError> {
        const COMMAND: &str = "commit-tree";
        let parents = parents
            .iter()
            .flat_map(|parent| ["-p".to_owned(), parent.to_string()]);
        let mut arguments = vec![tree.to_owned(), "-m".to_owned(), message.to_owned()];
        arguments.extend(parents);
        let change = || self.git.change(self.repository, COMMAND, arguments.clone());
        let mut answer = change().answer().await?;
        if answer.is_about_the_author() {
            // Le modifiche si possono mettere da parte anche prima di aver scelto nome ed email.
            answer = change().signed_by_git().answer().await?;
        }
        if answer.exit_code != Some(0) {
            return Err(answer.into_failure(COMMAND));
        }
        parse(COMMAND, &answer.stdout).map(ObjectId::as_commit)
    }
}
