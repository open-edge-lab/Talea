//! Creazione di uno stash, un passo alla volta.
//!
//! `git stash push` alla fine riporta tutto all'ultimo commit: anche i file di cui gli si è chiesto di
//! ignorare le modifiche (`git update-index --assume-unchanged`), che andrebbero persi. Per trovare le
//! modifiche entra inoltre nei repository che si trovano in questo, e avvia i loro programmi. Qui si
//! registra solo ciò che è indicato, e nella cartella di lavoro non cambia nulla.

use std::path::Path;

use talea_core::{CommitId, Head, RepositoryLayout, RepositoryPath};

use super::store_stash;
use crate::commit::read_commit;
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::ChangingGit;
use crate::stage::one_per_field;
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
    let base = content.head.commit().ok_or_else(|| GitError::Outdated {
        reason: "there is no commit to start from".to_owned(),
    })?;
    let folder = tempfile::tempdir().map_err(|error| GitError::file(Path::new("."), error))?;
    let work = Work { git, repository };
    let mut subject = read_commit(git.reader(), repository, base).await?.subject;
    subject.insert(0, ' ');
    subject.insert_str(0, &base.to_string()[..7]);
    let branch = match &content.head {
        Head::Branch { name, .. } | Head::Unborn { name } => name,
        Head::Detached { .. } => "(no branch)",
    };
    // Le due parti non hanno nulla in comune: insieme costano la metà del tempo.
    let tracked = async {
        let stage = folder.path().join("tracked");
        let (staged, all) = work.read_tracked(content, base, &stage).await?;
        let message = format!("index on {branch}: {subject}");
        let staged = work.commit(&staged, &[base], &message).await?;
        Ok::<_, GitError>((staged, all))
    };
    let new = async {
        if content.new.is_empty() {
            return Ok(None);
        }
        let stage = folder.path().join("new");
        work.add(&content.new, &stage).await?;
        let new = work.write_tree(&stage).await?;
        let message = format!("untracked files on {branch}: {subject}");
        work.commit(&new, &[], &message).await.map(Some)
    };
    let ((staged, all), new) = tokio::try_join!(tracked, new)?;
    let parents: Vec<_> = [base, staged].into_iter().chain(new).collect();
    let message = match message {
        Some(message) => format!("On {branch}: {message}"),
        None => format!("WIP on {branch}: {subject}"),
    };
    let stash = work.commit(&all, &parents, &message).await?;
    store_stash(git, repository, stash, &message).await?;
    Ok(stash)
}

struct Work<'a> {
    git: &'a ChangingGit,
    repository: &'a RepositoryLayout,
}

impl Work<'_> {
    /// Alberi dei file che git conosce: come sono in stage, e come sono nella cartella.
    async fn read_tracked(
        &self,
        content: &StashContent,
        base: CommitId,
        stage: &Path,
    ) -> Result<(String, String), GitError> {
        let start = self.run("read-tree", [base.to_string()], stage, Vec::new());
        start.await?;
        let staged = match &content.staged {
            Some(staged) => {
                let (arguments, input) = staged.request();
                self.run("update-index", arguments, stage, input).await?;
                self.write_tree(stage).await?
            }
            None => format!("{base}^{{tree}}"),
        };
        self.add(&content.tracked, stage).await?;
        Ok((staged, self.write_tree(stage).await?))
    }

    async fn run<I>(
        &self,
        command: &'static str,
        arguments: I,
        stage: &Path,
        input: Vec<u8>,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<std::ffi::OsString>,
    {
        let change = self.git.change(self.repository, command, arguments);
        // Gli hook dello stage non saprebbero che non è quello del repository.
        let change = change.with_stage(stage).without_hooks();
        change.about(input).run().await
    }

    /// Mette in uno stage i file come sono adesso, o li toglie se non ci sono più.
    async fn add(&self, files: &[RepositoryPath], stage: &Path) -> Result<(), GitError> {
        let options = [
            "--add",
            "--remove",
            // Un file che lo sparse checkout tiene fuori dal disco non è stato eliminato.
            "--ignore-skip-worktree-entries",
            "-z",
            "--stdin",
        ];
        let added = self.run("update-index", options, stage, one_per_field(files));
        added.await.map(drop)
    }

    async fn write_tree(&self, stage: &Path) -> Result<String, GitError> {
        let output = self.run("write-tree", [""; 0], stage, Vec::new()).await?;
        parse("write-tree", &output).map(|tree| tree.to_string())
    }

    async fn commit(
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

fn parse(command: &'static str, output: &[u8]) -> Result<ObjectId, GitError> {
    let output = String::from_utf8_lossy(output);
    ObjectId::parse(output.trim_end()).ok_or_else(|| GitError::InvalidOutput {
        command,
        reason: format!("unexpected answer {output:?}"),
    })
}
