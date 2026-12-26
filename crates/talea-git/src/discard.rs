//! Rinuncia alle modifiche locali.

use talea_core::{ChosenFiles, CommitId, DifferenceVersion, RepositoryLayout, RepositoryPath};

use crate::difference::version_of;
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::{ChangingGit, Git};
use crate::work_file::{self, WorkFile};

/// Contenuto dello stage in un certo momento, conservato fra gli oggetti di git.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedStage(ObjectId);

impl SavedStage {
    /// Stage senza modifiche rispetto a un commit.
    pub fn of_commit(commit: CommitId) -> Self {
        // Dove serve una cartella git accetta anche il commit che la contiene.
        Self(ObjectId::of_commit(commit))
    }
}

/// Primo file da riscrivere al cui posto si trova altro: una cartella, o un file che ha preso il posto di
/// una sua cartella.
///
/// Va cercato prima di scartare: per riscrivere il file git eliminerebbe ciò che trova, senza avvisare e
/// anche se non lo conosce.
pub fn find_obstructed<'a>(
    repository: &RepositoryLayout,
    files: impl IntoIterator<Item = &'a RepositoryPath>,
) -> Option<&'a RepositoryPath> {
    let mut files = files.into_iter();
    files.find(|path| {
        let found = WorkFile::find(repository.root(), path);
        matches!(found, WorkFile::Folder | WorkFile::Obstructed)
    })
}

/// Riassunto dello stage in un certo momento, per accorgersi se è cambiato. Vale anche con dei conflitti.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagePicture(DifferenceVersion);

pub async fn picture_stage(
    git: &ChangingGit,
    repository: &RepositoryLayout,
) -> Result<StagePicture, GitError> {
    let reading = git
        .reader()
        .reading(repository, "ls-files", ["--stage", "-z"]);
    reading
        .output()
        .await
        .map(|output| StagePicture(version_of(&output)))
}

/// Riporta i file di lavoro alla versione in stage.
pub async fn restore_from_stage(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let change = git.change(repository, "restore", ["--quiet", "--worktree"]);
    change.on_files(files.names()).run().await.map(drop)
}

/// Fra i file indicati, quelli che un commit contiene. `commit` può essere anche il nome completo di un
/// riferimento.
pub async fn files_in_commit(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &str,
    files: &ChosenFiles,
) -> Result<Vec<String>, GitError> {
    let options = ["-r", "--name-only", "-z", commit, "--"];
    let arguments = options.into_iter().chain(files.names());
    let reading = git.reading(repository, "ls-tree", arguments);
    let output = String::from_utf8_lossy(&reading.output().await?).into_owned();
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}

/// Toglie dei file di lavoro. Quelli che non ci sono già più vanno bene così.
pub fn remove_files(repository: &RepositoryLayout, files: &ChosenFiles) -> Result<(), GitError> {
    for path in files.iter() {
        if matches!(
            WorkFile::find(repository.root(), path),
            WorkFile::File { .. } | WorkFile::Link { .. }
        ) {
            let file = repository.root().join(path.as_str());
            work_file::remove(&file).map_err(|error| GitError::file(&file, error))?;
        }
    }
    Ok(())
}

/// Riporta stage e file di lavoro all'ultimo commit. I file che git non conosce restano.
pub async fn restore_last_commit(
    git: &ChangingGit,
    repository: &RepositoryLayout,
) -> Result<(), GitError> {
    let change = git.change(repository, "reset", ["--quiet", "--hard"]);
    change.run().await.map(drop)
}

/// Fallisce se nello stage ci sono dei conflitti: git non saprebbe conservarli.
pub async fn save_stage(
    git: &ChangingGit,
    repository: &RepositoryLayout,
) -> Result<SavedStage, GitError> {
    const COMMAND: &str = "write-tree";
    let output = git.change(repository, COMMAND, [""; 0]).run().await?;
    let output = String::from_utf8_lossy(&output);
    let tree = ObjectId::parse(output.trim_end());
    tree.map(SavedStage).ok_or_else(|| GitError::InvalidOutput {
        command: COMMAND,
        reason: format!("unexpected answer {output:?}"),
    })
}

/// Rimette lo stage com'era, senza toccare i file di lavoro.
pub async fn restore_stage(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stage: SavedStage,
) -> Result<(), GitError> {
    let SavedStage(tree) = stage;
    // Le voci uguali restano come sono, con ciò che git sa dei loro file: senza `--reset` un repository
    // con lo sparse checkout sembrerebbe aver perso quelli che non ha sul disco.
    let arguments = ["--reset".to_owned(), tree.to_string()];
    git.change(repository, "read-tree", arguments).run().await?;
    // Le altre vanno confrontate con i file, o git li rileggerebbe a ogni comando. Risponde con un
    // errore se qualcuno è modificato, e qui è normale.
    let refresh = ["-q", "--refresh"];
    let answer = git.change(repository, "update-index", refresh);
    answer.answer().await.map(drop)
}
