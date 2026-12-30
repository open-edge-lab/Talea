//! Ciò che si sa dei nomi, su disco. Un nome non contiene spazi: li ammette solo come divisione.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::PathBuf;

use talea_core::{ReferenceName, RepositoryLayout, WhyLeftOut};
use tempfile::NamedTempFile;

use super::learned::{Learned, Owner};

const NAME: &str = "talea-remote-names";

/// Più di così non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 64 * 1024 * 1024;

const OWN: &str = "own";
const SEEN: &str = "seen";
const NOT_ALLOWED: &str = "not-allowed";
const NOT_WRITTEN: &str = "not-written";
const SAME_FILE: &str = "same-file";
const IN_PLACE_OF: &str = "in-place-of";
const TAG_SAME_FILE: &str = "tag-same-file";
const TAG_NOT_ALLOWED: &str = "tag-not-allowed";
const TAG_NOT_WRITTEN: &str = "tag-not-written";

fn place(repository: &RepositoryLayout) -> PathBuf {
    repository.common_dir().join(NAME)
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
        (OWN, [name]) => learned.own(name),
        (SEEN, [name]) => {
            let name = (*name).to_owned();
            let owner = Owner {
                name,
                is_sure: false,
            };
            let place = crate::work_file::folded(&owner.name);
            learned.owners.insert(place, owner);
        }
        (NOT_ALLOWED, [name]) => leave_out(&mut learned.left_out, name, WhyLeftOut::NotAllowed),
        (NOT_WRITTEN, [name]) => leave_out(&mut learned.left_out, name, WhyLeftOut::NotWritten),
        (TAG_NOT_ALLOWED, [name]) => {
            leave_out(&mut learned.left_out_tags, name, WhyLeftOut::NotAllowed);
        }
        (TAG_NOT_WRITTEN, [name]) => {
            leave_out(&mut learned.left_out_tags, name, WhyLeftOut::NotWritten);
        }
        (SAME_FILE, [name, other]) => {
            let other = (*other).to_owned();
            leave_out(&mut learned.left_out, name, WhyLeftOut::SameFile { other });
        }
        (IN_PLACE_OF, [name, followed]) => {
            let followed = (*followed).to_owned();
            leave_out(
                &mut learned.left_out,
                name,
                WhyLeftOut::InPlaceOf { followed },
            );
        }
        (TAG_SAME_FILE, [name, other]) => {
            let other = (*other).to_owned();
            leave_out(
                &mut learned.left_out_tags,
                name,
                WhyLeftOut::SameFile { other },
            );
        }
        _ => {}
    }
}

fn leave_out(left_out: &mut BTreeMap<String, WhyLeftOut>, name: &str, why: WhyLeftOut) {
    left_out.insert(name.to_owned(), why);
}

pub(super) fn write(
    repository: &RepositoryLayout,
    known: &BTreeMap<String, Learned>,
) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(repository.common_dir())?;
    let mut writer = BufWriter::new(&mut file);
    for (remote, learned) in known {
        for Owner { name, is_sure } in learned.owners.values() {
            let kind = if *is_sure { OWN } else { SEEN };
            writeln!(writer, "{remote} {kind} {name}")?;
        }
        for (name, why) in &learned.left_out {
            let (kind, other) = match why {
                WhyLeftOut::NotAllowed => (NOT_ALLOWED, None),
                WhyLeftOut::NotWritten => (NOT_WRITTEN, None),
                WhyLeftOut::SameFile { other } => (SAME_FILE, Some(other)),
                WhyLeftOut::InPlaceOf { followed } => (IN_PLACE_OF, Some(followed)),
            };
            write_left_out(&mut writer, remote, kind, name, other)?;
        }
        for (name, why) in &learned.left_out_tags {
            let (kind, other) = match why {
                WhyLeftOut::NotAllowed => (TAG_NOT_ALLOWED, None),
                WhyLeftOut::NotWritten => (TAG_NOT_WRITTEN, None),
                WhyLeftOut::SameFile { other } | WhyLeftOut::InPlaceOf { followed: other } => {
                    (TAG_SAME_FILE, Some(other))
                }
            };
            write_left_out(&mut writer, remote, kind, name, other)?;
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
mod tests {
    use std::collections::BTreeMap;

    use talea_core::{RepositoryLayout, WhyLeftOut};

    use super::super::learned::{Learned, Owner};
    use super::{NAME, read, write};

    #[test]
    fn what_was_learned_is_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let layout = RepositoryLayout::Bare {
            git_dir: folder.path().to_owned(),
        };
        assert!(read(&layout).is_empty());
        let mut learned = Learned::default();
        learned.own("release/1.0");
        let seen = Owner {
            name: "old".to_owned(),
            is_sure: false,
        };
        learned.owners.insert("old".to_owned(), seen);
        let same = |other: &str| WhyLeftOut::SameFile {
            other: other.to_owned(),
        };
        let followed = "Topic".to_owned();
        learned.left_out = [
            ("Main".to_owned(), same("main")),
            ("aux".to_owned(), WhyLeftOut::NotAllowed),
            ("busy".to_owned(), WhyLeftOut::NotWritten),
            ("topic".to_owned(), WhyLeftOut::InPlaceOf { followed }),
        ]
        .into();
        let tags = [
            ("V1".to_owned(), same("v1")),
            ("busy".to_owned(), WhyLeftOut::NotWritten),
            ("nul".to_owned(), WhyLeftOut::NotAllowed),
        ];
        learned.leave_out_tags(tags.into());
        let known = BTreeMap::from([("origin".to_owned(), learned)]);
        write(&layout, &known).unwrap();
        assert_eq!(read(&layout), known);
        // Un server può rispondere qualsiasi cosa.
        let mut strange = known.clone();
        let own = strange.get_mut("origin").unwrap();
        own.left_out
            .insert("x own main".to_owned(), WhyLeftOut::NotAllowed);
        write(&layout, &strange).unwrap();
        assert_eq!(read(&layout), known);
        // Chi ci ha messo le mani non fa danni.
        let strange = "origin\norigin own a b\norigin own ../x\n\n origin own x\norigin else x\n";
        std::fs::write(folder.path().join(NAME), strange).unwrap();
        let left = read(&layout);
        assert!(left.values().all(|learned| learned.owners.is_empty()));
    }
}
