//! File identici a ciò che git scrive nella cartella, partendo dallo stage o da un commit.

use std::collections::BTreeSet;
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::registered::read_registered;
use crate::runner::Git;
use crate::staged_file::{SETTLED, read_entries};

const COMMAND: &str = "cat-file";

/// Quanti se ne leggono con un comando solo: per ognuno può partire un filtro, e il tempo è lo stesso per tutti.
const MOST_FILES: usize = 20;

/// La risposta si tiene in memoria.
const MOST_BYTES: u64 = 32 * 1024 * 1024;

/// File di lavoro, e il contenuto registrato da cui può venire.
struct Candidate {
    path: RepositoryPath,
    place: PathBuf,
    object: ObjectId,
}

/// Fra i file indicati, quelli identici a ciò che git scrive partendo dallo stage.
pub async fn written_from_stage(
    git: &Git,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    if names.is_empty() {
        return Ok(BTreeSet::new());
    }
    let entries = read_entries(git, repository, "--stage", &names).await?;
    let staged = files.into_iter().filter_map(|path| {
        let [entry] = entries.get(path.as_str())?.as_slice() else {
            return None;
        };
        (entry.version == SETTLED).then_some((path, entry.object))
    });
    checked_out(git, repository, staged).await
}

/// Fra i file indicati, quelli identici a ciò che git scrive partendo da un commit.
pub async fn written_exactly_from(
    git: &Git,
    repository: &RepositoryLayout,
    commit: &str,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    if names.is_empty() {
        return Ok(BTreeSet::new());
    }
    let registered = read_registered(git, repository, commit, &names).await?;
    let known = files.into_iter().filter_map(|path| {
        let object = registered.get(path.as_str())?.object;
        Some((path, object))
    });
    checked_out(git, repository, known).await
}

/// Fra i file indicati, ognuno con un contenuto registrato, quelli identici a ciò che git scrive partendo da lì. Con
/// alcuni filtri dal file non si risale alla versione registrata: uno che cifra, per esempio, può dare ogni volta un
/// risultato diverso.
///
/// Mancano quelli di cui non si riesce a sapere.
pub async fn checked_out(
    git: &Git,
    repository: &RepositoryLayout,
    files: impl IntoIterator<Item = (RepositoryPath, ObjectId)>,
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    let files = files.into_iter().map(|(path, object)| Candidate {
        place: repository.root().join(path.as_str()),
        object,
        path,
    });
    let mut groups = divide(files);
    let mut written = BTreeSet::new();
    while let Some(group) = groups.pop() {
        match compare(git, repository, &group).await {
            Ok(same) => written.extend(same),
            // Un filtro fermo, per esempio sulla rete, lo sarebbe anche per gli altri.
            Err(GitError::TimedOut { .. }) => break,
            // Basta un file per fermare git: gli altri si leggono da soli.
            Err(_) if group.len() > 1 => groups.extend(group.into_iter().map(|file| vec![file])),
            Err(_) => {}
        }
    }
    Ok(written)
}

impl Candidate {
    /// Git riceve un file per riga, e salta gli spazi con cui comincia il nome.
    fn fits_in_a_line(&self) -> bool {
        let name = self.path.as_str();
        !name.contains(['\n', '\r']) && !name.starts_with([' ', '\t'])
    }

    async fn is_like(&self, written: &[u8]) -> bool {
        // Prima la lunghezza: nella cartella può essere appena arrivato un file enorme.
        let found = tokio::fs::metadata(&self.place).await;
        let length = found.map(|found| found.len());
        if !length.is_ok_and(|length| u64::try_from(written.len()) == Ok(length)) {
            return false;
        }
        let content = tokio::fs::read(&self.place).await;
        content.is_ok_and(|content| content == written)
    }
}

/// Un file identico a quello registrato ha le stesse dimensioni: quelle sul disco bastano a dividere.
fn divide(files: impl Iterator<Item = Candidate>) -> Vec<Vec<Candidate>> {
    let (files, alone): (Vec<_>, Vec<_>) = files.partition(Candidate::fits_in_a_line);
    let mut groups: Vec<_> = alone.into_iter().map(|file| vec![file]).collect();
    // Così il primo comincia un gruppo.
    let mut bytes = MOST_BYTES;
    for file in files {
        let Ok(size) = file.place.metadata().map(|found| found.len()) else {
            continue;
        };
        if size > MOST_BYTES {
            continue;
        }
        bytes += size;
        match groups.last_mut() {
            Some(group) if group.len() < MOST_FILES && bytes < MOST_BYTES => group.push(file),
            _ => {
                bytes = size;
                groups.push(vec![file]);
            }
        }
    }
    groups
}

/// Ciò che git scriverebbe in un file partendo da un contenuto registrato.
pub async fn write_as_checked_out(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
    object: &ObjectId,
) -> Result<Vec<u8>, GitError> {
    let (path, object) = (format!("--path={path}"), object.to_string());
    let reading = git.reading(repository, COMMAND, ["--filters", &path, &object]);
    reading.of_work_files().output().await
}

async fn compare(
    git: &Git,
    repository: &RepositoryLayout,
    files: &[Candidate],
) -> Result<Vec<RepositoryPath>, GitError> {
    let mut same = Vec::new();
    if let [file] = files {
        let written = write_as_checked_out(git, repository, &file.path, &file.object).await?;
        same.extend(file.is_like(&written).await.then(|| file.path.clone()));
        return Ok(same);
    }
    // Precede ogni file. Le dimensioni che indica git sono quelle prima dei filtri, e non dicono dove finisce.
    let mark = format!("talea-{:016x}", RandomState::new().hash_one(files.len()));
    let request = files
        .iter()
        .map(|file| format!("{} {}\n", file.object, file.path));
    let request = request.collect::<String>().into_bytes();
    let header = format!("--batch={mark}");
    let reading = git.reading(repository, COMMAND, ["--filters", &header]);
    let output = reading.of_work_files().about(request).quickly().output();
    let output = output.await?;
    let contents = split(&output, &mark);
    if contents.len() != files.len() {
        return Err(GitError::InvalidOutput {
            command: COMMAND,
            reason: format!("{} files instead of {}", contents.len(), files.len()),
        });
    }
    for (file, written) in files.iter().zip(contents) {
        same.extend(file.is_like(written).await.then(|| file.path.clone()));
    }
    Ok(same)
}

/// Contenuti di una risposta: ognuno segue una riga con `mark`, e finisce con un a capo che non gli appartiene.
fn split<'a>(output: &'a [u8], mark: &str) -> Vec<&'a [u8]> {
    let line = format!("{mark}\n").into_bytes();
    let mut contents = Vec::new();
    let mut rest = output;
    while let Some(content) = rest.strip_prefix(line.as_slice()) {
        let next = content
            .windows(line.len() + 1)
            .position(|part| part[0] == b'\n' && part[1..] == line);
        let end = next.unwrap_or(content.len().saturating_sub(1));
        contents.push(&content[..end]);
        rest = content.get(end + 1..).unwrap_or_default();
    }
    contents
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn contents_are_told_apart() {
        let output = b"mark\nfirst\n\nmark\n\nmark\nlast, without an end\n";
        let expected: [&[u8]; 3] = [b"first\n", b"", b"last, without an end"];
        assert_eq!(split(output, "mark"), expected);
        assert_eq!(split(b"0000 missing\n", "mark"), Vec::<&[u8]>::new());
        assert_eq!(split(b"mark\n", "mark"), [b""]);
    }
}
