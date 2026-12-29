//! Che cosa contiene un file: proprio ciò che registra un commit, qualcosa che git conosce, o qualcosa di nuovo.
//!
//! Prima di scrivere un file git ce l'ha sempre fra i suoi oggetti, anche quando unisce due versioni. Il contrario non
//! vale: conosce anche ciò che l'utente ha messo in stage. Chi ha scritto un file lo dicono solo il nome e il contenuto
//! insieme.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use futures_util::future::join_all;
use talea_core::{RepositoryLayout, RepositoryPath};

use crate::checked_out::{checked_out, written_from_stage};
use crate::error::GitError;
use crate::hashing::{Purpose, hash_as_registered, hash_files};
use crate::object_id::ObjectId;
use crate::registered::{Registered, read_registered};
use crate::runner::{ChangingGit, Git};
use crate::work_file::{WorkFile, is_readable, is_work_file};

pub use self::stage::{same_as_staged, same_as_staged_in_any_case, staged_as_in};

mod stage;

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
    let names: Vec<_> = files.iter().map(|path| path.as_str().to_owned()).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let (registered, contents) = tokio::try_join!(
        read_registered(git.reader(), repository, commit, &names),
        read_contents(git, repository, files),
    )?;
    Ok(registered_in(&[registered], contents))
}

/// Come [`written_from`], per più commit insieme: ne basta uno. Di quelli che non ci sono non si sa nulla.
pub async fn written_from_any(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commits: &[String],
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let names: Vec<_> = files.iter().map(|path| path.as_str().to_owned()).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let commits = commits.iter();
    let registered =
        commits.map(|commit| read_registered(git.reader(), repository, commit, &names));
    let contents = read_contents(git, repository, files);
    let (registered, contents) = tokio::join!(join_all(registered), contents);
    let registered: Vec<_> = registered.into_iter().flatten().collect();
    Ok(registered_in(&registered, contents?))
}

/// File con il contenuto che uno di questi commit registra per loro.
fn registered_in(
    commits: &[BTreeMap<String, Registered>],
    contents: Vec<(RepositoryPath, ObjectId)>,
) -> BTreeSet<RepositoryPath> {
    let written = contents.into_iter().filter(|(path, content)| {
        let mut registered = commits
            .iter()
            .filter_map(|commit| commit.get(path.as_str()));
        registered.any(|registered| registered.object == *content)
    });
    written.map(|(path, _)| path).collect()
}

/// Come [`written_from`], anche dove dal file non si risale a ciò che il commit registra: con certi filtri, o se lì ci
/// sono già i fine riga di Windows. Costa di più, e serve solo quando qualcosa è andato storto.
pub async fn checked_out_from(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commit: &str,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let mut written = written_from(git, repository, commit, files.clone()).await?;
    let others = files.into_iter().filter(|path| !written.contains(path));
    let others: Vec<_> = others
        .filter(|path| is_regular(repository, path) && is_readable(repository, path))
        .collect();
    if others.is_empty() {
        return Ok(written);
    }
    let names: Vec<_> = others.iter().map(RepositoryPath::as_str).collect();
    let registered = read_registered(git.reader(), repository, commit, &names).await?;
    let bytes = read_bytes(git.reader(), repository, others).await?;
    let mut unknown = Vec::new();
    for (path, content) in bytes {
        match registered.get(path.as_str()) {
            Some(registered) if registered.object == content => {
                written.insert(path);
            }
            Some(registered) => unknown.push((path, registered.object)),
            None => {}
        }
    }
    written.extend(checked_out(git.reader(), repository, unknown).await?);
    Ok(written)
}

/// Fra i file nuovi indicati, quelli che git ha portato in una cartella rinominata: un commit li registra in
/// un'altra cartella, dove però non ci sono. Per ognuno, dove li registra.
pub async fn moved_from(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commit: &str,
    files: Vec<RepositoryPath>,
) -> Result<BTreeMap<RepositoryPath, RepositoryPath>, GitError> {
    if files.is_empty() {
        return Ok(BTreeMap::new());
    }
    let registered = read_registered(git.reader(), repository, commit, &[]).await?;
    let mut places: HashMap<_, Vec<_>> = HashMap::new();
    for (name, registered) in &registered {
        places
            .entry((last_part(name), &registered.object))
            .or_default()
            .push(name);
    }
    let regular = files.iter().filter(|path| is_regular(repository, path));
    let regular = regular.filter(|path| is_readable(repository, path));
    // Con i fine riga di Windows già nel commit contano i byte.
    let bytes = read_bytes(git.reader(), repository, regular.cloned().collect()).await?;
    let mut contents = read_contents(git, repository, files).await?;
    contents.extend(bytes);
    let missing = |name: &&String| {
        let path = RepositoryPath::parse(name.as_str())?;
        (!is_work_file(repository, &path)).then_some(path)
    };
    let moved = contents.iter().filter_map(|(path, content)| {
        let known = places.get(&(last_part(path.as_str()), content))?;
        Some((path.clone(), known.iter().find_map(missing)?))
    });
    Ok(moved.collect())
}

fn last_part(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Fra i file indicati, quelli con un contenuto che può aver scritto git: è fra i suoi oggetti, o viene dallo stage.
pub async fn known_contents(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let contents = read_contents(git, repository, files).await?;
    let (mut known, unknown) = divide(git.reader(), repository, contents).await?;
    // Una copia rimessa da Talea git la conosce byte per byte, senza passare dai filtri. Un collegamento non ne ha.
    let unknown = unknown.into_iter();
    let unknown = unknown
        .filter(|path| is_regular(repository, path))
        .collect();
    let bytes = read_bytes(git.reader(), repository, unknown).await?;
    let (copied, unknown) = divide(git.reader(), repository, bytes).await?;
    known.extend(copied);
    // Quasi mai, o solo per ciò che l'utente ha appena salvato.
    known.extend(written_from_stage(git.reader(), repository, unknown).await?);
    Ok(known)
}

fn is_regular(repository: &RepositoryLayout, path: &RepositoryPath) -> bool {
    let found = WorkFile::find(repository.root(), path);
    matches!(found, WorkFile::File { .. })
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
) -> Result<(BTreeSet<RepositoryPath>, Vec<RepositoryPath>), GitError> {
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
    for ((path, _), answer) in contents.into_iter().zip(answers) {
        if answer == "blob" {
            known.insert(path);
        } else {
            unknown.push(path);
        }
    }
    Ok((known, unknown))
}

/// Contenuto dei file come lo registrerebbe git. Mancano quelli che non sono né file né collegamenti, o che un altro
/// programma non lascia leggere.
pub(crate) async fn read_contents(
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
    let objects = hash_as_registered(git.reader(), repository, &names, Purpose::Recognise).await?;
    contents.extend(regular.into_iter().zip(objects));
    Ok(contents)
}
