//! File che contengono proprio ciò che c'è in stage, e stage che contiene proprio ciò che registra un commit.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{RepositoryLayout, RepositoryPath};

use super::read_contents;
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::registered::read_registered;
use crate::runner::{ChangingGit, Git};
use crate::staged_file::{Entry, SETTLED, read_entries};
use crate::work_file::folded;

/// Fra i file indicati, quelli che contengono proprio la versione in stage. Vale anche per quelli di cui si è chiesto a
/// git di non guardare le modifiche.
pub async fn same_as_staged(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    // Senza nomi si leggerebbe tutto lo stage.
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    let staged = read_entries(git.reader(), repository, "--stage", &names).await?;
    let contents = read_contents(git, repository, files).await?;
    Ok(same_as_one_of(contents, |path| staged.get(path.as_str())))
}

/// Come [`same_as_staged`], per dei file che lo stage può conoscere con altre maiuscole: dove il sistema non le distingue
/// sul disco sono gli stessi.
pub async fn same_as_staged_in_any_case(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let wanted: BTreeSet<_> = files.iter().map(|path| folded(path.as_str())).collect();
    if wanted.is_empty() {
        return Ok(BTreeSet::new());
    }
    let mut staged: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (name, entries) in read_entries(git.reader(), repository, "--stage", &[]).await? {
        let name = folded(&name);
        if wanted.contains(&name) {
            staged.entry(name).or_default().extend(entries);
        }
    }
    let contents = read_contents(git, repository, files).await?;
    Ok(same_as_one_of(contents, |path| {
        staged.get(&folded(path.as_str()))
    }))
}

/// Fra i file indicati, quelli con lo stesso contenuto di una delle voci dello stage che li riguardano.
fn same_as_one_of<'a>(
    contents: Vec<(RepositoryPath, ObjectId)>,
    entries_of: impl Fn(&RepositoryPath) -> Option<&'a Vec<Entry>>,
) -> BTreeSet<RepositoryPath> {
    let same = contents.into_iter().filter(|(path, content)| {
        let mut entries = entries_of(path).into_iter().flatten();
        entries.any(|entry| entry.version == SETTLED && entry.object == *content)
    });
    same.map(|(path, _)| path).collect()
}

/// Fra i file indicati, quelli di cui lo stage contiene proprio ciò che registra un commit, permessi compresi.
pub async fn staged_as_in(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &str,
    files: &[RepositoryPath],
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    if names.is_empty() {
        return Ok(BTreeSet::new());
    }
    let (registered, staged) = tokio::try_join!(
        read_registered(git, repository, commit, &names),
        read_entries(git, repository, "--stage", &names),
    )?;
    let is_same = |path: &&RepositoryPath| {
        let registered = registered.get(path.as_str());
        match (staged.get(path.as_str()).map(Vec::as_slice), registered) {
            (Some([entry]), Some(registered)) => {
                entry.version == SETTLED
                    && entry.object == registered.object
                    && entry.mode == registered.mode
            }
            (None, None) => true,
            _ => false,
        }
    };
    Ok(files.iter().filter(is_same).cloned().collect())
}
