//! Rinuncia alle modifiche locali.

use talea_core::{ChosenFiles, CommitId, DifferenceVersion, RepositoryLayout, RepositoryPath};

use crate::difference::version_of;
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::{ChangingGit, Reach};
use crate::stage::unstage_files;
use crate::staged_file::StagedFiles;
use crate::work_file::{self, WorkFile, is_repository};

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
    const COMMAND: &str = "restore";
    git.beware_of_files(files.names(), Reach::OneCommand)?;
    let change = git.change(repository, COMMAND, ["--quiet", "--worktree"]);
    let answer = change.on_files(files.names()).answer().await?;
    if answer.exit_code == Some(0) && !answer.has_failed_on_a_file() {
        Ok(())
    } else {
        Err(answer.into_failure(COMMAND))
    }
}

/// Toglie dei file di lavoro, e le cartelle che restano vuote. Quelli che non ci sono già più vanno bene
/// così. Se uno non si può togliere, gli altri se ne vanno comunque.
pub fn remove_files<'a>(
    repository: &RepositoryLayout,
    files: impl IntoIterator<Item = &'a RepositoryPath>,
) -> Result<(), GitError> {
    let mut outcome = Ok(());
    for path in files {
        if matches!(
            WorkFile::find(repository.root(), path),
            WorkFile::File { .. } | WorkFile::Link { .. }
        ) {
            let file = repository.root().join(path.as_str());
            let removed = work_file::remove(&file).map_err(|error| GitError::file(&file, error));
            work_file::remove_empty_folders(repository.root(), &file);
            outcome = outcome.and(removed);
        }
    }
    outcome
}

/// Riporta all'ultimo commit stage e file di lavoro, ma solo per i file indicati. Quelli che il commit non
/// contiene vengono tolti: chi chiama ne ha una copia.
///
/// `git reset --hard` riscriverebbe anche i file di cui gli si è chiesto di ignorare le modifiche, e quelli
/// cambiati nel frattempo.
pub async fn clear_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    unstage_files(git, repository, files).await?;
    let staged = StagedFiles::read(git.reader(), repository, files).await?;
    let (known, unknown): (Vec<_>, Vec<_>) = files.iter().partition(|path| staged.contains(path));
    remove_files(repository, unknown)?;
    // Di un altro repository lo stage ricorda solo il commit: i suoi file non riguardano questo.
    let is_file = |path: &&RepositoryPath| !is_repository(repository.root(), path);
    let known: Vec<_> = known.into_iter().filter(is_file).cloned().collect();
    if let Some(path) = find_obstructed(repository, &known) {
        let file = path.to_string();
        return Err(GitError::Obstructed { file });
    }
    match ChosenFiles::try_from(known) {
        Ok(known) => restore_from_stage(git, repository, &known).await,
        Err(_) => Ok(()),
    }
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
