//! Ciò che l'utente ha scritto in un file in conflitto.

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::conflicts::has_conflict_markers;
use crate::error::GitError;
use crate::known_contents::KnownContents;
use crate::runner::{ChangingGit, Git};
use crate::staged_file::{BASE, OURS, StagedFile, THEIRS};
use crate::version_merge::merge_file;
use crate::work_file::is_work_file;

/// Segni con cui git separa le versioni, seguiti da un nome.
const NAMED_MARKERS: [&[u8]; 3] = [b"<<<<<<< ", b"||||||| ", b">>>>>>> "];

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
        // Uno che manca non contiene nulla.
        if is_work_file(repository, path) && !is_as_shown(git.reader(), repository, path).await? {
            written.push(path.clone());
        }
    }
    Ok(written)
}

/// Vero se il file mostra insieme le versioni del conflitto, come le ha scritte git. I nomi accanto ai segni possono essere
/// altri: cambiano se il conflitto è stato riaperto.
async fn is_as_shown(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<bool, GitError> {
    if !has_conflict_markers(repository, path)? {
        return Ok(false);
    }
    let conflict = StagedFile::read_conflict(git, repository, path).await?;
    let versions = [OURS, BASE, THEIRS].map(|version| conflict.version(version));
    let versions = versions.map(|entry| entry.map(|entry| entry.object));
    let Some(merged) = merge_file(git, repository, versions).await? else {
        return Ok(false);
    };
    let file = repository.root().join(path.as_str());
    let content = std::fs::read(&file).map_err(|error| GitError::file(&file, error))?;
    Ok(without_names(&merged.content) == without_names(&content))
}

/// Le righe, senza i nomi accanto ai segni e senza la differenza fra i modi di andare a capo.
fn without_names(content: &[u8]) -> Vec<&[u8]> {
    let lines = content.split(|byte| *byte == b'\n');
    let lines = lines.map(|line| line.strip_suffix(b"\r").unwrap_or(line));
    let unnamed = |line: &'_ [u8]| {
        let mut markers = NAMED_MARKERS.iter();
        markers
            .find(|marker| line.starts_with(marker))
            .map(|marker| marker.len())
    };
    lines
        .map(|line| unnamed(line).map_or(line, |end| &line[..end]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::without_names;

    #[test]
    fn the_names_beside_the_markers_do_not_count() {
        let written = b"a\n<<<<<<< HEAD\nmine\n=======\ntheirs\n>>>>>>> topic\n";
        let reopened = b"a\r\n<<<<<<< ours\r\nmine\r\n=======\r\ntheirs\r\n>>>>>>> theirs\r\n";
        assert_eq!(without_names(written), without_names(reopened));
        let edited = b"a\n<<<<<<< HEAD\nmine\n=======\nboth\n>>>>>>> topic\n";
        assert_ne!(without_names(written), without_names(edited));
        // Non sono segni.
        assert_ne!(without_names(b"<<<<<<<x"), without_names(b"<<<<<<<y"));
    }
}
