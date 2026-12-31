//! File in conflitto: come se ne tiene una versione, e come si riconoscono.

use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind};

use talea_core::{ConflictSide, PausedOperation, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::merging_by_line::{OF_CONFLICT, has_merge_driver, merging_by_line};
use crate::paused::read_paused;
use crate::runner::{ChangingGit, Git, Reach};
use crate::shown_versions::marker_length;
use crate::staged_file::{BASE, Entry, OURS, StagedFile, THEIRS, read_entries};
use crate::version_merge::merge_favoring;
use crate::work_file::WorkFile;

fn number_of(side: ConflictSide) -> u8 {
    match side {
        ConflictSide::Ours => OURS,
        ConflictSide::Theirs => THEIRS,
    }
}

/// Il file risolto a favore di una parte.
///
/// Per intero se non è testo, o se chi ha preparato il repository non vuole che si unisca riga per riga (attributo
/// `merge`).
pub(crate) async fn settle(
    git: &Git,
    repository: &RepositoryLayout,
    conflict: &StagedFile,
    side: ConflictSide,
) -> Result<StagedFile, GitError> {
    let whole = conflict.settled_on(number_of(side));
    let versions = [OURS, BASE, THEIRS].map(|version| conflict.version(version));
    if versions[0].is_none() || versions[2].is_none() {
        return Ok(whole);
    }
    if !is_merged_by_line(git, repository, conflict.path()).await? {
        return Ok(whole);
    }
    let versions = versions.map(|entry| entry.map(Entry::registered));
    let [ours, base, theirs] = &versions;
    let versions = [ours.as_ref(), base.as_ref(), theirs.as_ref()];
    let merged = merge_favoring(git, repository, versions, side).await?;
    Ok(merged.map_or(whole, |merged| conflict.settled_with(&merged)))
}

pub(crate) async fn is_merged_by_line(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<bool, GitError> {
    let reading = git.reading(repository, "check-attr", ["-z", "--stdin", "merge"]);
    let output = reading.about(path.as_str().into()).output().await?;
    // Percorso, nome dell'attributo, valore.
    let output = String::from_utf8_lossy(&output);
    match output.split_terminator('\0').nth(2) {
        None | Some("unspecified" | "set" | "text") => Ok(true),
        Some("unset" | "binary" | "union") => Ok(false),
        Some(name) if has_merge_driver(git, repository, name).await? => {
            // Vale solo fra due commit: le modifiche locali tornano comunque riga per riga.
            let paused = read_paused(git, repository).await?;
            Ok(matches!(
                paused,
                None | Some(PausedOperation::WorkReturn { .. })
            ))
        }
        Some(_) => Ok(true),
    }
}

/// Scrive nel file tutte e due le versioni di un conflitto aperto, con i segni che le separano.
pub(crate) async fn show_both(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<(), GitError> {
    const COMMAND: &str = "checkout";
    // Il programma del repository potrebbe mostrarne una sola.
    let by_line = merging_by_line(git.reader(), repository, OF_CONFLICT).await?;
    git.beware_of_files([path.as_str()], Reach::OneCommand)?;
    let change = git.change(repository, COMMAND, ["--quiet", "--merge"]);
    let change = change.with_settings(&by_line).on_files([path.as_str()]);
    let answer = change.answer().await?;
    if answer.exit_code == Some(0) && !answer.has_failed_on_a_file() {
        Ok(())
    } else {
        Err(answer.into_failure(COMMAND))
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
    let mut expected = b"<=>".iter().peekable();
    let mut line = Vec::new();
    while let Some(sign) = expected.peek() {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return Ok(false),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(failure(error)),
        }
        if marker_length(line.trim_ascii_end(), **sign).is_some() {
            expected.next();
        }
    }
    Ok(true)
}

/// Leggere più file di così richiede più tempo che chiedere a git quali sono in conflitto: di solito nessuno.
const FEW_FILES: usize = 50;

/// Fallisce se uno di questi file è in conflitto, e mostra ancora tutte e due le versioni.
pub(crate) async fn refuse_open_conflicts(
    git: &Git,
    repository: &RepositoryLayout,
    files: &[&RepositoryPath],
) -> Result<(), GitError> {
    let mut files = files.to_vec();
    if files.len() > FEW_FILES {
        let open = read_entries(git, repository, "--unmerged", &[]).await?;
        files.retain(|path| open.contains_key(path.as_str()));
    }
    let is_marked = |path: &&&RepositoryPath| has_conflict_markers(repository, path);
    let marked = files.iter().filter(|path| is_marked(path).unwrap_or(false));
    let marked: Vec<_> = marked.map(|path| path.as_str()).collect();
    // Quasi sempre nessuno, e non serve chiedere altro a git. I segni possono anche far parte di un testo.
    if marked.is_empty() {
        return Ok(());
    }
    let open = read_entries(git, repository, "--unmerged", &marked).await?;
    match marked.iter().find(|name| open.contains_key(**name)) {
        Some(name) => Err(GitError::MarkersLeft {
            file: (*name).to_owned(),
        }),
        None => Ok(()),
    }
}

/// Vero se nello stage c'è ancora almeno un file con più versioni.
pub async fn has_conflicts(git: &Git, repository: &RepositoryLayout) -> Result<bool, GitError> {
    let open = read_entries(git, repository, "--unmerged", &[]).await?;
    Ok(!open.is_empty())
}
