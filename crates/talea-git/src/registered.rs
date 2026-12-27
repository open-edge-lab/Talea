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
    let registered = read_registered(git, repository, &commit.to_string(), names).await?;
    let known = names.iter().filter(|name| registered.contains_key(**name));
    Ok(known.map(|name| (*name).to_owned()).collect())
}

/// Come un commit registra un file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    pub mode: String,
    pub object: ObjectId,
}

/// Contenuti registrati da un commit, per nome. Senza nomi, o se sono molti, quelli di tutti i file.
pub async fn read_registered(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &str,
    names: &[&str],
) -> Result<BTreeMap<String, Registered>, GitError> {
    let reading = git.reading(repository, "ls-tree", ["-r", "-z", commit, "--"]);
    let output = reading.among(names).output().await?;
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
