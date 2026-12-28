//! Le versioni dei file che una patch nomina, da quale parte e in quale arriva.

use std::collections::BTreeMap;

use talea_core::RepositoryLayout;

use super::Files;
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::registered::Registered;
use crate::runner::Git;
use crate::touched::read_patched_names;

/// Una patch più lunga non la si guarda.
const LONGEST_BYTES: u64 = 64 * 1024 * 1024;

/// Come una patch indica le versioni di un file. I nomi dei contenuti sono abbreviati.
#[derive(Debug, Default, PartialEq, Eq)]
struct Section<'a> {
    before: &'a str,
    after: &'a str,
    old_mode: Option<&'a str>,
    new_mode: Option<&'a str>,
}

/// I file prima della patch in corso, e dopo. Mancano quelli di cui la patch non dice che cosa contenevano, o di cui
/// git non ha più il contenuto: chi ha scritto una patch può averla spedita da un altro computer.
pub async fn read_versions(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<(Files, Files), GitError> {
    let place = repository.git_dir().join("rebase-apply/patch");
    let is_short = place
        .metadata()
        .is_ok_and(|found| found.len() <= LONGEST_BYTES);
    let (Ok(patch), Some(names)) = (
        std::fs::read(&place).map_err(|error| tracing::info!(%error, "there is no patch")),
        read_patched_names(git, repository)
            .await
            .filter(|_| is_short),
    ) else {
        return Ok((Files::new(), Files::new()));
    };
    let patch = String::from_utf8_lossy(&patch);
    let sections = divide(&patch);
    // Una per file, nello stesso ordine.
    if sections.len() != names.len() {
        return Ok((Files::new(), Files::new()));
    }
    let objects = sections.iter().flat_map(|it| [it.before, it.after]);
    let known = resolve(git, repository, objects.collect()).await?;
    let (mut base, mut theirs) = (Files::new(), Files::new());
    for (name, section) in names.into_iter().zip(&sections) {
        let find = |object: &str, mode: Option<&str>| {
            let object = known.get(object).copied()?;
            let mode = mode.unwrap_or("100644").to_owned();
            Some(Registered { mode, object })
        };
        if let Some(before) = find(section.before, section.old_mode) {
            base.insert(name.clone(), before);
        }
        let mode = section.new_mode.or(section.old_mode);
        if let Some(after) = find(section.after, mode) {
            theirs.insert(name, after);
        }
    }
    Ok((base, theirs))
}

/// Le parti di una patch, una per file. Una riga di contenuto comincia sempre con un altro carattere.
fn divide(patch: &str) -> Vec<Section<'_>> {
    let mut sections = Vec::new();
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            sections.push(Section::default());
            continue;
        }
        let Some(section) = sections.last_mut() else {
            continue;
        };
        if let Some(mode) = line.strip_prefix("old mode ") {
            section.old_mode = Some(mode);
        } else if let Some(mode) = line.strip_prefix("new mode ") {
            section.new_mode = Some(mode);
        } else if let Some(mode) = line.strip_prefix("new file mode ") {
            section.new_mode = Some(mode);
        } else if let Some(mode) = line.strip_prefix("deleted file mode ") {
            section.old_mode = Some(mode);
        } else if let Some(versions) = line.strip_prefix("index ") {
            let (objects, mode) = match versions.split_once(' ') {
                Some((objects, mode)) => (objects, Some(mode)),
                None => (versions, None),
            };
            if let Some((before, after)) = objects.split_once("..") {
                (section.before, section.after) = (before, after);
                section.old_mode = section.old_mode.or(mode);
            }
        }
    }
    sections
}

/// I nomi interi dei contenuti che git conosce. La patch può averla scritta chiunque: solo delle cifre arrivano a git.
async fn resolve(
    git: &Git,
    repository: &RepositoryLayout,
    objects: Vec<&str>,
) -> Result<BTreeMap<String, ObjectId>, GitError> {
    let is_name = |object: &&str| {
        let is_long = object.len() >= 4;
        is_long && object.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    let is_nothing = |object: &&str| object.bytes().all(|byte| byte == b'0');
    let wanted = objects.into_iter().filter(is_name);
    let wanted: Vec<_> = wanted.filter(|object| !is_nothing(object)).collect();
    if wanted.is_empty() {
        return Ok(BTreeMap::new());
    }
    let format = "--batch-check=%(objecttype) %(objectname)";
    let reading = git.reading(repository, "cat-file", [format]);
    let output = reading.about(wanted.join("\n").into_bytes()).output();
    let output = output.await?;
    let output = String::from_utf8_lossy(&output);
    // Una riga per ognuno. Dove non c'è, o i nomi possibili sono più d'uno, lo dice con altre parole.
    let found = wanted
        .iter()
        .zip(output.lines())
        .filter_map(|(name, line)| {
            let object = ObjectId::parse(line.strip_prefix("blob ")?)?;
            Some(((*name).to_owned(), object))
        });
    Ok(found.collect())
}

#[cfg(test)]
mod tests {
    use super::{Section, divide};

    #[test]
    fn every_file_has_its_versions() {
        let patch = "From 1 Mon\nSubject: a\n\n---\n\
            diff --git a/one.txt b/one.txt\nindex a1b2..c3d4 100644\n--- a/one.txt\n+++ b/one.txt\n\
            @@ -1 +1 @@\n-index 1..2\n+diff --git x\n\
            diff --git a/new.txt b/new.txt\nnew file mode 100755\nindex 0000..e5f6\n\
            diff --git a/old.txt b/old.txt\ndeleted file mode 100644\nindex f7a8..0000\n";
        let expected = [
            Section {
                before: "a1b2",
                after: "c3d4",
                old_mode: Some("100644"),
                new_mode: None,
            },
            Section {
                before: "0000",
                after: "e5f6",
                old_mode: None,
                new_mode: Some("100755"),
            },
            Section {
                before: "f7a8",
                after: "0000",
                old_mode: Some("100644"),
                new_mode: None,
            },
        ];
        assert_eq!(divide(patch), expected);
    }
}
