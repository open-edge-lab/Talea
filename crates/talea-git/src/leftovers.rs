//! File che git ha scritto prima di fermarsi a metà, e che sembrano dell'utente.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use talea_core::{CommitId, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::hashing::hash_as_registered;
use crate::object_id::ObjectId;
use crate::runner::{ChangingGit, Git};
use crate::steps::{OF_REBASE, OF_SERIES, read_list};
use crate::work_file::WorkFile;

/// Commit su cui si è fermata una copia o un rebase, se non ha già finito di applicarlo.
pub async fn read_current(git: &Git, repository: &RepositoryLayout) -> Option<CommitId> {
    // Fermo su un commit da modificare (`edit`): è già tutto nel branch.
    let is_applied = repository.git_dir().join("rebase-merge/amend").exists();
    for name in ["CHERRY_PICK_HEAD", "REBASE_HEAD"] {
        let commit = format!("{name}^{{commit}}");
        let reading = git.reading(repository, "rev-parse", ["--verify", "--quiet", &commit]);
        if let Ok(output) = reading.output().await {
            let commit = CommitId::parse(String::from_utf8_lossy(&output).trim_end());
            return commit.filter(|_| !is_applied);
        }
    }
    None
}

/// Commit che un'operazione in pausa stava applicando, o sta per riprovare.
pub async fn read_incoming(git: &Git, repository: &RepositoryLayout) -> Option<CommitId> {
    let mut named = Vec::new();
    for todo in [OF_REBASE, OF_SERIES] {
        let todo = read_list(repository.git_dir(), todo).await;
        let todo = todo.ok().flatten().unwrap_or_default();
        let picks = todo.lines().filter_map(|line| {
            let mut words = line.split_whitespace();
            let command = words.next()?;
            let commit = words.next()?;
            let is_commit = commit.bytes().all(|byte| byte.is_ascii_hexdigit());
            (is_commit && !matches!(command, "exec" | "x")).then(|| commit.to_owned())
        });
        named.extend(picks.take(1));
    }
    let special = ["CHERRY_PICK_HEAD", "REBASE_HEAD"].map(str::to_owned);
    for name in named.into_iter().chain(special) {
        let commit = format!("{name}^{{commit}}");
        let reading = git.reading(repository, "rev-parse", ["--verify", "--quiet", &commit]);
        let Ok(output) = reading.output().await else {
            continue;
        };
        if let Some(commit) = CommitId::parse(String::from_utf8_lossy(&output).trim_end()) {
            return Some(commit);
        }
    }
    None
}

/// Fra i file indicati, quelli che contengono proprio ciò che un commit registra per loro. Il commit si può
/// indicare anche con il nome completo di un riferimento.
pub async fn written_from(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commit: &str,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let names = files.iter().map(RepositoryPath::as_str);
    let names = names.filter(|_| files.len() <= 100);
    let registered = read_objects(git.reader(), repository, commit, names).await?;
    let contents = read_contents(git, repository, files).await?;
    let written = contents.into_iter();
    let written = written.filter(|(path, content)| registered.get(path.as_str()) == Some(content));
    Ok(written.map(|(path, _)| path).collect())
}

/// Fra i file indicati, quelli con un contenuto che un commit registra, anche se con un altro nome.
pub async fn registered_in(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commit: &str,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let registered = read_objects(git.reader(), repository, commit, []).await?;
    let registered: HashSet<_> = registered.into_values().collect();
    let contents = read_contents(git, repository, files).await?;
    let known = contents.into_iter();
    let known = known.filter(|(_, content)| registered.contains(content));
    Ok(known.map(|(path, _)| path).collect())
}

/// Fra i nomi indicati, quelli che un commit registra.
pub async fn registered_names(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
    names: &[&str],
) -> Result<Vec<String>, GitError> {
    let commit = commit.to_string();
    let registered = read_objects(git, repository, &commit, names.iter().copied()).await?;
    Ok(registered.into_keys().collect())
}

/// Contenuti registrati da un commit, per nome. Senza `names` sono tutti.
async fn read_objects<'a>(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &'a str,
    names: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, ObjectId>, GitError> {
    let arguments = ["-r", "-z", commit, "--"].into_iter().chain(names);
    let output = git.reading(repository, "ls-tree", arguments);
    let output = output.output().await?;
    let output = String::from_utf8_lossy(&output);
    // Per ogni file `<modo> <tipo> <oggetto>`, un tab e il nome.
    let lines = output.split_terminator('\0').filter_map(|line| {
        let (description, name) = line.split_once('\t')?;
        let object = ObjectId::parse(description.rsplit(' ').next()?)?;
        Some((name.to_owned(), object))
    });
    Ok(lines.collect())
}

/// Contenuto dei file come lo registrerebbe git. Mancano quelli che non sono né file né collegamenti.
async fn read_contents(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<Vec<(RepositoryPath, ObjectId)>, GitError> {
    let mut contents = Vec::new();
    let mut regular = Vec::new();
    for path in files {
        match WorkFile::find(repository.root(), &path) {
            WorkFile::File { .. } => regular.push(path),
            WorkFile::Link { target } => {
                let target = target.to_string_lossy().replace('\\', "/").into_bytes();
                let change = git.change(repository, "hash-object", ["--stdin"]);
                let output = change.about(target).run().await?;
                let object = ObjectId::parse(String::from_utf8_lossy(&output).trim_end());
                contents.extend(object.map(|object| (path, object)));
            }
            _ => {}
        }
    }
    let names: Vec<_> = regular.iter().map(ToString::to_string).collect();
    let objects = hash_as_registered(git.reader(), repository, &names).await?;
    contents.extend(regular.into_iter().zip(objects));
    Ok(contents)
}
