//! Ciò che l'utente ha scritto in un file in conflitto.

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::conflicts::has_conflict_markers;
use crate::error::GitError;
use crate::known_contents::KnownContents;
use crate::runner::{ChangingGit, Git};
use crate::shown_versions::ShownVersions;
use crate::staged_file::{BASE, OURS, StagedFile, THEIRS};
use crate::version_merge::{Lines, merge_contents, read_versions};
use crate::work_file::is_work_file;

/// Fra i file di un conflitto, ancora aperto o già risolto, quelli che contengono qualcosa di più di ciò che registrano
/// questi commit.
pub async fn find_hand_written(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &[RepositoryPath],
    commits: &[String],
) -> Result<Vec<RepositoryPath>, GitError> {
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    let known = KnownContents::registered(git.reader(), repository, commits, &names).await;
    let known = known
        .and_in_conflict(git.reader(), repository, &names)
        .await?;
    let known = known.among(git, repository, files).await?;
    let mut written = Vec::new();
    for path in files.iter().filter(|path| !known.contains(path)) {
        // Di uno eliminato dopo averlo messo in stage, è lì ciò che non si conosce.
        let is_missing = !is_work_file(repository, path);
        if is_missing || !is_as_shown(git.reader(), repository, path).await? {
            written.push(path.clone());
        }
    }
    Ok(written)
}

/// Vero se il file mostra insieme le versioni del conflitto, come le ha scritte git.
pub(crate) async fn is_as_shown(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<bool, GitError> {
    if !has_conflict_markers(repository, path)? {
        return Ok(false);
    }
    let file = repository.root().join(path.as_str());
    let content = std::fs::read(&file).map_err(|error| GitError::file(&file, error))?;
    let conflict = StagedFile::read_conflict(git, repository, path).await?;
    let versions = [OURS, BASE, THEIRS].map(|version| conflict.version(version));
    let versions = versions.map(|entry| entry.map(|entry| entry.object));
    let versions = read_versions(git, repository, versions).await?;
    is_shown_by_git(
        git,
        repository,
        versions.each_ref().map(Vec::as_slice),
        &content,
    )
    .await
}

/// Vero se git scrive proprio questo per mostrare insieme le versioni di un file: la nostra, quella di partenza e la
/// loro.
pub(crate) async fn is_shown_by_git(
    git: &Git,
    repository: &RepositoryLayout,
    versions: [&[u8]; 3],
    content: &[u8],
) -> Result<bool, GitError> {
    let Some(shown) = ShownVersions::read(content) else {
        return Ok(false);
    };
    for lines in Lines::every(git) {
        let merged = merge_contents(git, repository, versions, None, *lines).await?;
        let written = merged.as_ref().map(|merged| merged.content.as_slice());
        if written.and_then(ShownVersions::read).as_ref() == Some(&shown) {
            return Ok(true);
        }
    }
    Ok(false)
}
