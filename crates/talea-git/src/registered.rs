//! Come un commit registra i file.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{CommitId, RepositoryLayout};

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::Git;
use crate::work_file::folded;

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

/// Vero se un commit registra qualcosa al posto di uno dei file indicati: lui, una cartella con il suo nome, o un file con
/// il nome di una sua cartella. Maiuscole e minuscole contano solo dove il sistema le distingue.
pub async fn has_registered_there(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    files: &[String],
) -> Result<bool, GitError> {
    let registered = read_registered(git, repository, &commit.to_string(), &[]).await?;
    let registered: BTreeSet<_> = registered.keys().map(|name| folded(name)).collect();
    let mut files = files.iter().map(|name| folded(name));
    Ok(files.any(|file| {
        let mut parents = file.match_indices('/').map(|(end, _)| &file[..end]);
        let inside = format!("{file}/");
        let mut following = registered.range(inside.clone()..);
        registered.contains(&file)
            || parents.any(|parent| registered.contains(parent))
            || following
                .next()
                .is_some_and(|name| name.starts_with(&inside))
    }))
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
