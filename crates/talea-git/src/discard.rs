//! Rinuncia alle modifiche locali.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, DifferenceVersion, RepositoryLayout, RepositoryPath};
use tempfile::{NamedTempFile, TempPath};

use crate::difference::version_of;
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::replacing;
use crate::runner::{ChangingGit, Git, Reach};
use crate::staged_file::StagedFiles;
use crate::stamps::Stamps;
use crate::status::read_status;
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

/// Vero se un commit non cambierebbe nulla. Falso se non si riesce a saperlo.
pub async fn is_stage_empty(git: &Git, repository: &RepositoryLayout) -> bool {
    is_stage_as_in(git, repository, "HEAD").await
}

/// Vero se lo stage è proprio quello conservato. Falso se non si riesce a saperlo.
pub async fn is_stage(git: &Git, repository: &RepositoryLayout, stage: SavedStage) -> bool {
    is_stage_as_in(git, repository, &stage.0.to_string()).await
}

async fn is_stage_as_in(git: &Git, repository: &RepositoryLayout, tree: &str) -> bool {
    let arguments = ["--cached", "--quiet", tree, "--"];
    let reading = git.reading(repository, "diff-index", arguments);
    reading.output().await.is_ok()
}

/// Riporta i file di lavoro alla versione in stage.
pub async fn restore_from_stage(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    const COMMAND: &str = "restore";
    git.beware_of_files(files.names(), Reach::OneCommand)?;
    let restoring = || {
        let change = git.change(repository, COMMAND, ["--quiet", "--worktree"]);
        change.on_files(files.names())
    };
    let answer = match restoring().answer().await {
        Err(GitError::Busy { .. }) => {
            // Qualcun altro sta usando lo stage. Per scrivere i file basta leggerlo, e se ne può leggere una copia.
            let copy = copy_stage(repository)?;
            let change = restoring().with_stage(&copy).without_stage();
            change.without_hooks().answer().await?
        }
        answer => answer?,
    };
    // Alla fine parte `post-checkout`, che può rispondere con un errore o scrivere le stesse parole di git: se è
    // andata male lo dicono i file.
    let may_have_failed = answer.exit_code != Some(0) || answer.has_failed_on_a_file();
    if may_have_failed && !are_as_staged(git.reader(), repository, files).await? {
        return Err(answer.into_failure(COMMAND));
    }
    Ok(())
}

/// Copia dello stage com'è adesso.
pub(crate) fn copy_stage(repository: &RepositoryLayout) -> Result<TempPath, GitError> {
    let stage = repository.git_dir().join("index");
    let failure = |error| GitError::file(&stage, error);
    let copy = NamedTempFile::new().map_err(failure)?.into_temp_path();
    std::fs::copy(&stage, &copy).map_err(failure)?;
    Ok(copy)
}

/// Vero se per git nessuno di questi file ha modifiche fuori dallo stage.
pub(crate) async fn are_as_staged(
    git: &Git,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<bool, GitError> {
    let status = read_status(git, repository).await?;
    let mut changed = status.unstaged.iter();
    Ok(!changed.any(|change| files.names().any(|name| name == change.path)))
}

/// Fra i file indicati, quelli che contengono proprio la versione in stage.
pub async fn as_staged(
    git: &Git,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let Ok(files) = ChosenFiles::try_from(files) else {
        return Ok(BTreeSet::new());
    };
    let (status, staged) = tokio::try_join!(
        read_status(git, repository),
        StagedFiles::read(git, repository, &files),
    )?;
    let changed: BTreeSet<_> = status.unstaged.iter().map(|it| it.path.as_str()).collect();
    let is_same = |path: &&RepositoryPath| {
        // Uno che lo stage non conosce lo stato lo elenca a parte, o per niente se è ignorato.
        staged.contains(path) && !changed.contains(path.as_str())
    };
    Ok(files.iter().filter(is_same).cloned().collect())
}

/// Toglie dei file di lavoro, e le cartelle che restano vuote. Quelli che non ci sono già più vanno bene
/// così. Se uno non si può togliere, o è stato salvato dopo `seen`, gli altri se ne vanno comunque.
pub fn remove_files<'a>(
    repository: &RepositoryLayout,
    files: impl IntoIterator<Item = &'a RepositoryPath>,
    seen: &Stamps,
) -> Result<(), GitError> {
    let mut outcome = Ok(());
    for path in files {
        if matches!(
            WorkFile::find(repository.root(), path),
            WorkFile::File { .. } | WorkFile::Link { .. }
        ) {
            let file = repository.root().join(path.as_str());
            let removed = replacing::remove(&file, seen.of_file(path));
            work_file::remove_empty_folders(repository.root(), &file);
            outcome = outcome.and(removed);
        }
    }
    outcome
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
    refresh(git, repository).await
}

/// Confronta con i file le voci appena riscritte, o git li rileggerebbe a ogni comando. Risponde con un errore se
/// qualcuno è modificato, e qui è normale.
async fn refresh(git: &ChangingGit, repository: &RepositoryLayout) -> Result<(), GitError> {
    let answer = git.change(repository, "update-index", ["-q", "--refresh"]);
    answer.answer().await.map(drop)
}

/// Porta lo stage da un commit a un altro senza toccare i file: ciò che conteneva di diverso resta. Serve se intanto un
/// altro programma ha creato dei commit.
pub async fn carry_stage(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    from: CommitId,
    to: CommitId,
) -> Result<(), GitError> {
    let options = ["-m", "-i"].map(str::to_owned);
    let arguments = options
        .into_iter()
        .chain([from.to_string(), to.to_string()]);
    git.change(repository, "read-tree", arguments).run().await?;
    refresh(git, repository).await
}
