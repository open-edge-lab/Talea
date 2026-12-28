//! Che cosa di uno stash non c'è più nella cartella.

use talea_core::{CommitId, RepositoryLayout, RepositoryPath};

use crate::authorship::checked_out_from;
use crate::error::GitError;
use crate::registered::read_registered;
use crate::runner::ChangingGit;
use crate::work_file::is_work_file;

/// Fra i file indicati, quelli che nella cartella non sono come li registra uno stash.
pub async fn find_absent(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
    files: Vec<RepositoryPath>,
) -> Result<Vec<RepositoryPath>, GitError> {
    if files.is_empty() {
        return Ok(files);
    }
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    let (work, new) = (stash.to_string(), format!("{stash}^3"));
    let mut registered = read_registered(git.reader(), repository, &work, &names).await?;
    // Uno stash ha un commit per i file nuovi solo se ce ne sono.
    let known = read_registered(git.reader(), repository, &new, &names).await;
    registered.extend(known.unwrap_or_default());
    let is_kept = |path: &RepositoryPath| registered.contains_key(path.as_str());
    let (kept, deleted): (Vec<_>, Vec<_>) = files.into_iter().partition(is_kept);
    let mut there = checked_out_from(git, repository, &work, kept.clone()).await?;
    let also = checked_out_from(git, repository, &new, kept.clone()).await;
    there.extend(also.unwrap_or_default());
    let absent = kept.into_iter().filter(|path| !there.contains(path));
    // Uno che lo stash elimina non deve essere tornato.
    let deleted = deleted.into_iter();
    let present = deleted.filter(|path| is_work_file(repository, path));
    Ok(absent.chain(present).collect())
}
