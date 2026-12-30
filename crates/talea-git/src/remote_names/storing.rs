//! Ciò che si sa dei nomi, su disco. Un nome non contiene spazi: li ammette solo come divisione.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::PathBuf;
use std::time::SystemTime;

use talea_core::{CommitId, ReferenceName, RepositoryLayout, WhyLeftOut};
use tempfile::NamedTempFile;

use super::learned::Learned;
use crate::object_id::ObjectId;

const NAME: &str = "talea-remote-names";

/// Più di così non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 64 * 1024 * 1024;

const LISTED: &str = "listed";
const OWN: &str = "own";
const SEEN: &str = "seen";
const NOT_ALLOWED: &str = "not-allowed";
const TOO_LONG: &str = "too-long";
const NOT_WRITTEN: &str = "not-written";
const SAME_FILE: &str = "same-file";
const IN_PLACE_OF: &str = "in-place-of";
const UNKNOWN: &str = "unknown";
const FAILED: &str = "failed";
const TAG_SAME_FILE: &str = "tag-same-file";
const TAG_NOT_ALLOWED: &str = "tag-not-allowed";
const TAG_TOO_LONG: &str = "tag-too-long";
const TAG_NOT_WRITTEN: &str = "tag-not-written";
const TAG_ABSENT: &str = "tag-absent";

fn place(repository: &RepositoryLayout) -> PathBuf {
    repository.common_dir().join(NAME)
}

/// Quando è stato scritto, e quanto è lungo: da qui si capisce se lo ha cambiato un'altra Talea.
pub(super) type Stamp = Option<(SystemTime, u64)>;

pub(super) fn read_stamp(repository: &RepositoryLayout) -> Stamp {
    let found = std::fs::metadata(place(repository)).ok()?;
    Some((found.modified().ok()?, found.len()))
}

/// Ciò che non si capisce si ignora: al più lo si chiede di nuovo al remoto.
pub(super) fn read(repository: &RepositoryLayout) -> BTreeMap<String, Learned> {
    let mut content = String::new();
    let read = File::open(place(repository))
        .and_then(|file| file.take(LONGEST_BYTES).read_to_string(&mut content));
    if let Err(error) = read {
        if error.kind() != io::ErrorKind::NotFound {
            tracing::warn!(%error, "the names of the remote branches were not read");
        }
        return BTreeMap::new();
    }
    let mut known = BTreeMap::new();
    for line in content.lines() {
        let fields: Vec<_> = line.split(' ').collect();
        if let [remote, kind, names @ ..] = &fields[..]
            && names
                .iter()
                .all(|name| ReferenceName::parse(*name).is_some())
        {
            let learned: &mut Learned = known.entry((*remote).to_owned()).or_default();
            add(learned, kind, names);
        }
    }
    known
}

fn add(learned: &mut Learned, kind: &str, names: &[&str]) {
    match (kind, names) {
        (LISTED, []) => learned.is_listed = true,
        (OWN, [name]) => learned.own(name, None),
        (OWN, [name, commits @ ..]) => {
            // Dal più recente.
            for commit in commits.iter().rev() {
                learned.own(name, CommitId::parse(commit));
            }
        }
        (SEEN, [name]) => learned.saw(name, None),
        (SEEN, [name, commit]) => learned.saw(name, CommitId::parse(commit)),
        (UNKNOWN, [name]) => learned.leave_place(name, None),
        (FAILED, [name]) => learned.fail(name),
        (NOT_ALLOWED, [name]) => learned.leave_out(name, WhyLeftOut::NotAllowed),
        (TOO_LONG, [name]) => learned.leave_out(name, WhyLeftOut::TooLong),
        (NOT_WRITTEN, [name]) => learned.leave_out(name, WhyLeftOut::NotWritten),
        (SAME_FILE, [name, other]) => {
            let other = (*other).to_owned();
            learned.leave_out(name, WhyLeftOut::SameFile { other });
        }
        (IN_PLACE_OF, [name, followed]) => {
            let followed = (*followed).to_owned();
            learned.leave_out(name, WhyLeftOut::InPlaceOf { followed });
        }
        (TAG_NOT_ALLOWED, [name]) => leave_out_tag(learned, name, WhyLeftOut::NotAllowed),
        (TAG_TOO_LONG, [name]) => leave_out_tag(learned, name, WhyLeftOut::TooLong),
        (TAG_NOT_WRITTEN, [name]) => leave_out_tag(learned, name, WhyLeftOut::NotWritten),
        (TAG_ABSENT, [name, target]) => {
            let target = ObjectId::parse(target);
            let absent = target.map(|target| ((*name).to_owned(), target));
            learned.absent_tags.extend(absent);
        }
        (TAG_SAME_FILE, [name, other]) => {
            let other = (*other).to_owned();
            leave_out_tag(learned, name, WhyLeftOut::SameFile { other });
        }
        _ => {}
    }
}

fn leave_out_tag(learned: &mut Learned, name: &str, why: WhyLeftOut) {
    learned.left_out_tags.insert(name.to_owned(), why);
}

pub(super) fn write(
    repository: &RepositoryLayout,
    known: &BTreeMap<String, Learned>,
) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(repository.common_dir())?;
    let mut writer = BufWriter::new(&mut file);
    for (remote, learned) in known {
        if learned.is_listed {
            writeln!(writer, "{remote} {LISTED}")?;
        }
        for owner in learned.owners.values() {
            let kind = if owner.is_sure { OWN } else { SEEN };
            write!(writer, "{remote} {kind} {}", owner.name)?;
            for commit in owner.commit.iter().chain(&owner.earlier) {
                write!(writer, " {commit}")?;
            }
            writeln!(writer)?;
        }
        for (kind, names) in [(UNKNOWN, &learned.unknown), (FAILED, &learned.failed)] {
            for name in names {
                write_left_out(&mut writer, remote, kind, name, None)?;
            }
        }
        for (name, why) in &learned.left_out {
            let (kind, other) = match why {
                WhyLeftOut::NotAllowed => (NOT_ALLOWED, None),
                WhyLeftOut::TooLong => (TOO_LONG, None),
                WhyLeftOut::NotWritten => (NOT_WRITTEN, None),
                WhyLeftOut::SameFile { other } => (SAME_FILE, Some(other)),
                WhyLeftOut::InPlaceOf { followed } => (IN_PLACE_OF, Some(followed)),
            };
            write_left_out(&mut writer, remote, kind, name, other)?;
        }
        for (name, why) in &learned.left_out_tags {
            let (kind, other) = match why {
                WhyLeftOut::NotAllowed => (TAG_NOT_ALLOWED, None),
                WhyLeftOut::TooLong => (TAG_TOO_LONG, None),
                WhyLeftOut::NotWritten => (TAG_NOT_WRITTEN, None),
                WhyLeftOut::SameFile { other } | WhyLeftOut::InPlaceOf { followed: other } => {
                    (TAG_SAME_FILE, Some(other))
                }
            };
            write_left_out(&mut writer, remote, kind, name, other)?;
        }
        for (name, target) in &learned.absent_tags {
            writeln!(writer, "{remote} {TAG_ABSENT} {name} {target}")?;
        }
    }
    writer.flush()?;
    drop(writer);
    // Sostituisce il file, senza scriverci dentro: potrebbe essere un collegamento.
    file.persist(place(repository))?;
    Ok(())
}

/// Un nome che non è ammesso può contenere qualsiasi cosa: quello si dice solo finché Talea resta aperta.
fn write_left_out(
    writer: &mut impl Write,
    remote: &str,
    kind: &str,
    name: &str,
    other: Option<&String>,
) -> io::Result<()> {
    if ReferenceName::parse(name).is_none() {
        return Ok(());
    }
    match other {
        Some(other) => writeln!(writer, "{remote} {kind} {name} {other}"),
        None => writeln!(writer, "{remote} {kind} {name}"),
    }
}

#[cfg(test)]
mod tests;
