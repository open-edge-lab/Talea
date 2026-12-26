//! Come un commit registra i file.

use std::collections::BTreeMap;

use talea_core::{CommitId, RepositoryLayout};

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::Git;

/// Fra i nomi indicati, quelli che un commit registra.
pub async fn registered_names(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    names: &[&str],
) -> Result<Vec<String>, GitError> {
    let commit = commit.to_string();
    let registered = read_registered(git, repository, &commit, names.iter().copied()).await?;
    Ok(registered.into_keys().collect())
}

/// Come un commit registra un file.
#[derive(Debug)]
pub struct Registered {
    pub mode: String,
    pub object: ObjectId,
}

/// Contenuti registrati da un commit, per nome. Senza `names` sono tutti.
pub async fn read_registered<'a>(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &'a str,
    names: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, Registered>, GitError> {
    let arguments = ["-r", "-z", commit, "--"].into_iter().chain(names);
    let output = git.reading(repository, "ls-tree", arguments);
    let output = output.output().await?;
    let output = String::from_utf8_lossy(&output);
    // Per ogni file `<modo> <tipo> <oggetto>`, un tab e il nome.
    let lines = output.split_terminator('\0').filter_map(|line| {
        let (description, name) = line.split_once('\t')?;
        let (mode, object) = (
            description.split(' ').next()?,
            description.rsplit(' ').next()?,
        );
        let registered = Registered {
            mode: mode.to_owned(),
            object: ObjectId::parse(object)?,
        };
        Some((name.to_owned(), registered))
    });
    Ok(lines.collect())
}
