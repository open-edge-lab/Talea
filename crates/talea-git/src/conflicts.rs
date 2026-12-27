//! File in conflitto: le loro versioni, la scelta e i ripensamenti.

use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind};

use talea_core::{
    ChosenFiles, ConflictSide, RepositoryLayout, RepositoryPath, Resolution, ResolvedConflict,
};

use crate::error::GitError;
use crate::runner::{ChangingGit, Git, Reach};
use crate::staged_file::{Entry, OURS, SETTLED, StagedFile, THEIRS, read_entries};
use crate::work_file::{self, WorkFile};

fn number_of(side: ConflictSide) -> u8 {
    match side {
        ConflictSide::Ours => OURS,
        ConflictSide::Theirs => THEIRS,
    }
}

/// Risolve un conflitto con una delle due versioni, per intero. Se quella parte aveva eliminato il file,
/// il file sparisce.
pub async fn choose_side(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
    side: ConflictSide,
) -> Result<(), GitError> {
    let conflict = StagedFile::read_conflict(git.reader(), repository, path).await?;
    if !StagedFile::read(git.reader(), repository, path)
        .await?
        .has_conflict()
    {
        // Era già risolto: git ritrova le versioni solo in un conflitto aperto.
        conflict.restore(git, repository).await?;
    }
    let settled = conflict.settled_on(number_of(side));
    // Prima il file: se un altro programma lo tiene aperto, il conflitto resta com'è.
    if settled.is_missing() {
        let file = repository.root().join(path.as_str());
        if WorkFile::find(repository.root(), path) != WorkFile::Folder {
            work_file::remove(&file).map_err(|error| GitError::file(&file, error))?;
            work_file::remove_empty_folders(repository.root(), &file);
        }
    } else {
        write_version(git, repository, path, side).await?;
    }
    settled.restore(git, repository).await
}

async fn write_version(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
    side: ConflictSide,
) -> Result<(), GitError> {
    let option = match side {
        ConflictSide::Ours => "--ours",
        ConflictSide::Theirs => "--theirs",
    };
    write(git, repository, path, option).await
}

async fn write(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
    option: &str,
) -> Result<(), GitError> {
    const COMMAND: &str = "checkout";
    git.beware_of_files([path.as_str()], Reach::OneCommand)?;
    let change = git.change(repository, COMMAND, ["--quiet", option]);
    let answer = change.on_files([path.as_str()]).answer().await?;
    if answer.exit_code == Some(0) && !answer.has_failed_on_a_file() {
        Ok(())
    } else {
        Err(answer.into_failure(COMMAND))
    }
}

/// Scrive nel file tutte e due le versioni di un conflitto aperto, con i segni che le separano.
pub(crate) async fn show_both(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<(), GitError> {
    write(git, repository, path, "--merge").await
}

/// Riapre un conflitto: nello stage tornano le sue versioni, e nel file i segni con cui git le mostra
/// insieme.
pub async fn reopen_conflict(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<(), GitError> {
    let conflict = StagedFile::read_conflict(git.reader(), repository, path).await?;
    conflict.restore(git, repository).await?;
    match (conflict.version(OURS), conflict.version(THEIRS)) {
        (Some(_), Some(_)) => show_both(git, repository, path).await,
        // Una parte lo ha eliminato: git lascia nella cartella la versione dell'altra.
        (Some(_), None) => write_version(git, repository, path, ConflictSide::Ours).await,
        (None, Some(_)) => write_version(git, repository, path, ConflictSide::Theirs).await,
        (None, None) => Ok(()),
    }
}

/// Vero se un file contiene ancora i segni con cui git mostra insieme le due versioni.
pub fn has_conflict_markers(
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<bool, GitError> {
    if !matches!(
        WorkFile::find(repository.root(), path),
        WorkFile::File { .. }
    ) {
        return Ok(false);
    }
    let file = repository.root().join(path.as_str());
    let failure = |error| GitError::file(&file, error);
    let mut reader = BufReader::new(File::open(&file).map_err(failure)?);
    // Nell'ordine in cui compaiono.
    let mut expected = [b"<<<<<<<", b"=======", b">>>>>>>"].into_iter().peekable();
    let mut line = Vec::new();
    while let Some(marker) = expected.peek() {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return Ok(false),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(failure(error)),
        }
        let rest = line.strip_prefix(marker.as_slice());
        if rest.is_some_and(|rest| rest.first().is_none_or(u8::is_ascii_whitespace)) {
            expected.next();
        }
    }
    Ok(true)
}

/// Vero se nello stage c'è ancora almeno un file con più versioni.
pub async fn has_conflicts(git: &Git, repository: &RepositoryLayout) -> Result<bool, GitError> {
    let open = read_entries(git, repository, "--unmerged", &[]).await?;
    Ok(!open.is_empty())
}

/// Conflitti già risolti dell'operazione in corso, e come.
pub async fn read_resolved(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ResolvedConflict>, GitError> {
    let conflicts = read_entries(git, repository, "--resolve-undo", &[]).await?;
    if conflicts.is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<_> = conflicts.keys().map(String::as_str).collect();
    let mut staged = read_entries(git, repository, "--stage", &names).await?;
    let resolved = conflicts.into_iter().filter_map(|(path, conflict)| {
        let entries = staged.remove(&path).unwrap_or_default();
        let is_open = entries.iter().any(|entry| entry.version != SETTLED);
        (!is_open).then(|| ResolvedConflict {
            resolution: resolution(&conflict, entries.first()),
            path,
        })
    });
    Ok(resolved.collect())
}

fn resolution(conflict: &[Entry], chosen: Option<&Entry>) -> Resolution {
    let is_version = |version: u8| {
        let known = conflict.iter().find(|entry| entry.version == version);
        match (known, chosen) {
            (Some(known), Some(chosen)) => {
                known.object == chosen.object && known.mode == chosen.mode
            }
            (known, chosen) => known.is_none() && chosen.is_none(),
        }
    };
    if is_version(OURS) {
        Resolution::Ours
    } else if is_version(THEIRS) {
        Resolution::Theirs
    } else {
        Resolution::Edited
    }
}

/// Segna come risolto un conflitto, con ciò che il file contiene adesso.
pub async fn mark_resolved(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<(), GitError> {
    crate::stage::stage_files(git, repository, &ChosenFiles::from(path.clone())).await
}
