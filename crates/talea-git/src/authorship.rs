//! Chi ha scritto un file: un comando di git, o qualcun altro mentre quello lavorava.
//!
//! Lo dice il contenuto. Prima di scrivere un file git ce l'ha sempre fra i suoi oggetti, anche quando unisce due
//! versioni; ciò che un altro programma ha appena salvato non lo conosce ancora.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::hashing::{Purpose, hash_as_registered, hash_files};
use crate::object_id::ObjectId;
use crate::registered::read_registered;
use crate::runner::{ChangingGit, Git};
use crate::staged_file::{SETTLED, read_entries};
use crate::work_file::{WorkFile, is_readable, is_work_file};

/// Con più nomi di così non starebbero nella riga di comando: si legge tutto.
const MOST_NAMES: usize = 100;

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
    let names = names.filter(|_| files.len() <= MOST_NAMES);
    let registered = read_registered(git.reader(), repository, commit, names).await?;
    let contents = read_contents(git, repository, files).await?;
    let written = contents.into_iter();
    let written = written.filter(|(path, content)| {
        let registered = registered.get(path.as_str());
        registered.is_some_and(|registered| registered.object == *content)
    });
    Ok(written.map(|(path, _)| path).collect())
}

/// Fra i file nuovi indicati, quelli che git ha portato in una cartella rinominata: un commit li registra in
/// un'altra cartella, dove però non ci sono.
pub async fn moved_from(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commit: &str,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let registered = read_registered(git.reader(), repository, commit, []).await?;
    let mut places: HashMap<_, Vec<_>> = HashMap::new();
    for (name, registered) in &registered {
        places
            .entry((last_part(name), &registered.object))
            .or_default()
            .push(name);
    }
    let contents = read_contents(git, repository, files).await?;
    let is_missing = |name: &&String| {
        let path = RepositoryPath::parse(name.as_str());
        path.is_some_and(|path| !is_work_file(repository, &path))
    };
    let moved = contents.iter().filter(|(path, content)| {
        let known = places.get(&(last_part(path.as_str()), content));
        known.is_some_and(|names| names.iter().any(is_missing))
    });
    Ok(moved.map(|(path, _)| path.clone()).collect())
}

fn last_part(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Fra i file indicati, quelli il cui contenuto è fra gli oggetti di git.
///
/// Se un filtro dà ogni volta un risultato diverso non lo si può sapere. Quando non parte nessun hook git ha appena
/// scritto i file, e si crede a lui; altrimenti possono essere passati dei minuti, e il dubbio resta.
pub async fn known_contents(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let contents = read_contents(git, repository, files).await?;
    let (mut known, unknown) = divide(git.reader(), repository, contents).await?;
    // Una copia rimessa da Talea git la conosce byte per byte, senza passare dai filtri. Un collegamento non ne ha.
    let unknown = unknown.into_iter().map(|(path, _)| path);
    let unknown = unknown.filter(|path| {
        matches!(
            WorkFile::find(repository.root(), path),
            WorkFile::File { .. }
        )
    });
    let bytes = read_bytes(git.reader(), repository, unknown.collect()).await?;
    let (copied, unknown) = divide(git.reader(), repository, bytes).await?;
    known.extend(copied);
    if !git.may_run_hooks() {
        known.extend(with_changing_results(git, repository, unknown).await?);
    }
    Ok(known)
}

/// Fra i file indicati, con i loro byte, quelli che un filtro registra ogni volta in modo diverso: per esempio perché li
/// cifra. Il loro contenuto non dice chi li ha scritti.
async fn with_changing_results(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: Vec<(RepositoryPath, ObjectId)>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let paths: Vec<_> = files.iter().map(|(path, _)| path.clone()).collect();
    let mut results = Vec::new();
    for _ in 0..2 {
        let contents = read_contents(git, repository, paths.clone()).await?;
        results.push(contents.into_iter().collect::<HashMap<_, _>>());
    }
    // Se intanto sono cambiati i byte, il file lo ha appena salvato l'utente.
    let now = read_bytes(git.reader(), repository, paths).await?;
    let is_same = |file: &(RepositoryPath, ObjectId)| files.contains(file);
    let same = now.into_iter().filter(is_same).map(|(path, _)| path);
    Ok(same
        .filter(|path| results[0].get(path) != results[1].get(path))
        .collect())
}

/// Contenuto dei file byte per byte, come lo registrerebbe git senza filtri.
async fn read_bytes(
    git: &Git,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<Vec<(RepositoryPath, ObjectId)>, GitError> {
    let names: Vec<_> = files.iter().map(ToString::to_string).collect();
    let objects = hash_files(git, repository, &names, Purpose::Recognise).await?;
    Ok(files.into_iter().zip(objects).collect())
}

/// File con un contenuto che git ha fra i suoi oggetti, e gli altri.
async fn divide(
    git: &Git,
    repository: &RepositoryLayout,
    contents: Vec<(RepositoryPath, ObjectId)>,
) -> Result<(BTreeSet<RepositoryPath>, Vec<(RepositoryPath, ObjectId)>), GitError> {
    const COMMAND: &str = "cat-file";
    if contents.is_empty() {
        return Ok((BTreeSet::new(), Vec::new()));
    }
    let objects = contents.iter().map(|(_, object)| format!("{object}\n"));
    let request: String = objects.collect();
    let reading = git.reading(repository, COMMAND, ["--batch-check=%(objecttype)"]);
    let reading = reading.of_real_objects().about(request.into_bytes());
    let output = reading.output().await?;
    let output = String::from_utf8_lossy(&output);
    // Una riga per oggetto: il tipo, oppure l'identificatore e `missing`.
    let answers: Vec<_> = output.lines().collect();
    if answers.len() != contents.len() {
        return Err(GitError::InvalidOutput {
            command: COMMAND,
            reason: format!("unexpected answer {output:?}"),
        });
    }
    let (mut known, mut unknown) = (BTreeSet::new(), Vec::new());
    for ((path, object), answer) in contents.into_iter().zip(answers) {
        if answer == "blob" {
            known.insert(path);
        } else {
            unknown.push((path, object));
        }
    }
    Ok((known, unknown))
}

/// Fra i file indicati, quelli di cui lo stage contiene proprio ciò che registra un commit, permessi compresi.
pub async fn staged_as_in(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &str,
    files: &[RepositoryPath],
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let mut names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    if names.is_empty() {
        return Ok(BTreeSet::new());
    }
    if names.len() > MOST_NAMES {
        names.clear();
    }
    let (registered, staged) = tokio::try_join!(
        read_registered(git, repository, commit, names.iter().copied()),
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

/// Vero se lo stage è proprio quello che ha calcolato un comando di git: allora fra gli oggetti ci sono anche le sue
/// cartelle. Chi mette in stage un file non le registra.
pub async fn is_stage_of_git(
    git: &ChangingGit,
    repository: &RepositoryLayout,
) -> Result<bool, GitError> {
    let failure = |error| GitError::file(Path::new("index"), error);
    let folder = tempfile::tempdir().map_err(failure)?;
    let (stage, objects) = (folder.path().join("index"), folder.path().join("objects"));
    std::fs::create_dir(&objects).map_err(failure)?;
    std::fs::copy(repository.git_dir().join("index"), &stage).map_err(failure)?;
    let change = git.change(repository, "write-tree", [""; 0]);
    let change = change.with_stage(&stage).with_new_objects_in(&objects);
    change.without_hooks().run().await?;
    // Ciò che mancava lo ha scritto lì.
    let mut written = std::fs::read_dir(&objects).map_err(failure)?;
    Ok(written.next().is_none())
}

/// Contenuto dei file come lo registrerebbe git. Mancano quelli che non sono né file né collegamenti, o che un altro
/// programma non lascia leggere.
async fn read_contents(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<Vec<(RepositoryPath, ObjectId)>, GitError> {
    let mut contents = Vec::new();
    let mut regular = Vec::new();
    for path in files {
        match WorkFile::find(repository.root(), &path) {
            WorkFile::File { .. } if is_readable(repository, &path) => regular.push(path),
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
