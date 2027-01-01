//! Le versioni di un file in conflitto, se è un testo che si può unire riga per riga.

use talea_core::{
    ConflictKind, ConflictSource, RepositoryLayout, TextEncoding, WholeReason, is_binary,
};

use super::encoding::encoding_of;
use crate::difference::{LARGEST_BYTES, version_of};
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::registered::Registered;
use crate::runner::Git;
use crate::staged_file::{BASE, Entry, OURS, StagedFile, THEIRS};
use crate::version_merge::is_file;

const COMMAND: &str = "cat-file";

/// Come comincia un file che Git LFS tiene altrove, e quanto può essere lungo.
const POINTER: &[u8] = b"version https://git-lfs.github.com/spec/";
const LONGEST_POINTER_BYTES: usize = 1024;

pub struct Versions {
    pub ours: Content,
    pub theirs: Content,
    /// Manca se lo hanno aggiunto tutte e due.
    pub base: Option<Content>,
    /// La stessa per tutte: il risultato ne può avere una sola.
    pub encoding: TextEncoding,
    /// Permessi del risultato: valgono quelli di chi li ha cambiati.
    pub mode: String,
}

pub struct Content {
    pub object: ObjectId,
    pub bytes: Vec<u8>,
}

impl Versions {
    /// Al loro posto il motivo, se si può scegliere solo una versione intera. `is_merged` dice se il file si unisce riga
    /// per riga.
    pub async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        conflict: &StagedFile,
        is_merged: impl Future<Output = Result<bool, GitError>>,
    ) -> Result<Result<Self, WholeReason>, GitError> {
        let version = |number| conflict.version(number).map(Entry::registered);
        let (Some(ours), base, Some(theirs)) = (version(OURS), version(BASE), version(THEIRS))
        else {
            return Ok(Err(WholeReason::Removed));
        };
        let known = || {
            [Some(&ours), Some(&theirs), base.as_ref()]
                .into_iter()
                .flatten()
        };
        if !known().all(is_file) {
            return Ok(Err(WholeReason::NotAFile));
        }
        let objects: Vec<_> = known().map(|version| version.object).collect();
        // Quasi sempre servono tutti e due: insieme arrivano nel tempo di uno.
        let (is_merged, contents) =
            tokio::join!(is_merged, read_contents(git, repository, &objects));
        if !is_merged? {
            return Ok(Err(WholeReason::KeptWhole));
        }
        let mut contents = match contents {
            Err(GitError::OutputTooLarge { .. }) => return Ok(Err(WholeReason::TooLarge)),
            contents => contents?,
        };
        if contents.iter().any(|content| is_binary(content)) {
            return Ok(Err(WholeReason::Binary));
        }
        if contents.iter().any(|content| is_pointer(content)) {
            return Ok(Err(WholeReason::Pointer));
        }
        let encoding = encoding_of(contents.iter().map(Vec::as_slice));
        let mut next = |version: &Registered| Content {
            object: version.object,
            bytes: contents.remove(0),
        };
        let mode = match &base {
            Some(base) if base.mode == ours.mode => &theirs.mode,
            _ => &ours.mode,
        };
        Ok(Ok(Self {
            mode: mode.clone(),
            ours: next(&ours),
            theirs: next(&theirs),
            base: base.as_ref().map(next),
            encoding,
        }))
    }

    /// La nostra, quella di partenza e la loro.
    pub fn in_order(&self) -> [&[u8]; 3] {
        let base = self.base.as_ref().map(|base| base.bytes.as_slice());
        [
            &self.ours.bytes,
            base.unwrap_or_default(),
            &self.theirs.bytes,
        ]
    }
}

/// Che cosa hanno fatto le due parti di un file, dalle versioni che ne restano.
pub fn kind_of(conflict: &StagedFile) -> ConflictKind {
    let [base, ours, theirs] =
        [BASE, OURS, THEIRS].map(|number| conflict.version(number).is_some());
    match (base, ours, theirs) {
        (true, true, true) => ConflictKind::BothModified,
        (false, true, true) => ConflictKind::BothAdded,
        (true, false, true) => ConflictKind::DeletedByUs,
        (true, true, false) => ConflictKind::DeletedByThem,
        (false, true, false) => ConflictKind::AddedByUs,
        (false, false, true) => ConflictKind::AddedByThem,
        (_, false, false) => ConflictKind::BothDeleted,
    }
}

pub fn source_of(conflict: &StagedFile) -> ConflictSource {
    let versions = format!("{:?}", conflict.entries());
    ConflictSource(version_of(versions.as_bytes()).0)
}

/// Ognuna con il suo fine riga, che all'ultima può mancare.
pub fn lines_of(content: &[u8]) -> Vec<&[u8]> {
    content.split_inclusive(|byte| *byte == b'\n').collect()
}

fn is_pointer(content: &[u8]) -> bool {
    content.len() <= LONGEST_POINTER_BYTES && content.starts_with(POINTER)
}

/// Tutti insieme, con un comando solo. Rinuncia se uno è troppo grande.
async fn read_contents(
    git: &Git,
    repository: &RepositoryLayout,
    objects: &[ObjectId],
) -> Result<Vec<Vec<u8>>, GitError> {
    let request: Vec<_> = objects.iter().map(ToString::to_string).collect();
    let reading = git.reading(repository, COMMAND, ["--batch"]);
    let reading = reading.of_real_objects();
    let reading = reading.about((request.join("\n") + "\n").into_bytes());
    let largest = LARGEST_BYTES * 3;
    let output = reading.up_to(largest).output().await?;
    let contents = parse_batch(&output, objects).ok_or_else(|| GitError::InvalidOutput {
        command: COMMAND,
        reason: "the versions of a file did not arrive".to_owned(),
    })?;
    if contents
        .iter()
        .any(|content| content.len() as u64 > LARGEST_BYTES)
    {
        return Err(GitError::OutputTooLarge {
            command: COMMAND.to_owned(),
            limit_bytes: LARGEST_BYTES,
        });
    }
    Ok(contents)
}

/// Per ognuno `<oggetto> blob <lunghezza>`, il contenuto e un a capo.
fn parse_batch(mut output: &[u8], objects: &[ObjectId]) -> Option<Vec<Vec<u8>>> {
    let mut contents = Vec::with_capacity(objects.len());
    for object in objects {
        let end = output.iter().position(|byte| *byte == b'\n')?;
        let header = std::str::from_utf8(&output[..end]).ok()?;
        let length = header.strip_prefix(&format!("{object} blob "))?;
        let length: usize = length.parse().ok()?;
        let rest = &output[end + 1..];
        contents.push(rest.get(..length)?.to_vec());
        output = rest.get(length..)?.strip_prefix(b"\n")?;
    }
    Some(contents)
}

#[cfg(test)]
mod tests {
    use super::{is_pointer, parse_batch};
    use crate::object_id::ObjectId;

    #[test]
    fn contents_are_read_one_after_the_other() {
        let objects = ["a1", "b2"].map(|digits| ObjectId::parse(&digits.repeat(20)).unwrap());
        let [one, other] = &objects;
        let output = format!("{one} blob 4\na\n\nb\n{other} blob 0\n\n");
        let expected = [b"a\n\nb".to_vec(), Vec::new()];
        assert_eq!(parse_batch(output.as_bytes(), &objects).unwrap(), expected);
        for wrong in [
            format!("{one} missing\n"),
            format!("{one} blob 9\na\n"),
            format!("{one} blob 1\nab\n"),
            format!("{one} tree 1\na\n"),
            String::new(),
        ] {
            assert_eq!(parse_batch(wrong.as_bytes(), &objects), None, "{wrong}");
        }
    }

    #[test]
    fn files_kept_elsewhere_are_recognised() {
        let pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:1\nsize 12\n";
        assert!(is_pointer(pointer.as_bytes()));
        assert!(!is_pointer(b"version 2\n"));
        assert!(!is_pointer(
            (pointer.to_owned() + &"x".repeat(2000)).as_bytes()
        ));
    }
}
