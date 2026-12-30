//! Ciò che un remoto dice di avere: i suoi branch e i suoi tag, con i commit a cui portano.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{CommitId, ReferenceName};

use super::download::Download;
use crate::error::GitError;
use crate::known_references::{BRANCHES, TAGS};
use crate::network_failure::network_failure;
use crate::object_id::ObjectId;
use crate::runner::LONGEST_LIST_BYTES;
use crate::work_file::folded;

/// In fondo al nome di un tag vuol dire "il commit a cui porta".
const TARGET: &str = "^{}";

#[derive(Debug, Default)]
pub(crate) struct Listed {
    branches: BTreeMap<String, CommitId>,
    tags: BTreeMap<String, ListedTag>,
    pub unreadable: Unreadable,
}

/// Quelli che qui non si possono nemmeno indicare, perché il loro nome non è testo. I nomi sono da mostrare, e basta.
#[derive(Debug, Default)]
pub(crate) struct Unreadable {
    pub branches: BTreeSet<String>,
    pub tags: BTreeSet<String>,
    /// I nomi dei file che git scriverebbe qui per i branch, come li vede il disco.
    files: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListedTag {
    pub object: ObjectId,
    /// Dove porta: è lo stesso oggetto, se il tag non ne ha uno che lo descrive.
    pub target: ObjectId,
}

impl Listed {
    pub(super) async fn read(download: &Download<'_>, has_tags: bool) -> Result<Self, GitError> {
        const LIST: &str = "ls-remote";
        let kinds = ["--heads"].into_iter().chain(has_tags.then_some("--tags"));
        let arguments = kinds.chain(["--end-of-options", download.remote]);
        let listing = download.git.change(download.repository, LIST, arguments);
        let listing = listing.over(download.network).keeping_output();
        let answer = listing.answer().await?;
        if answer.exit_code != Some(0) {
            return Err(network_failure(answer, LIST));
        }
        if u64::try_from(answer.stdout.len()).unwrap_or(u64::MAX) >= LONGEST_LIST_BYTES {
            // Ne manca l'inizio: quei branch sembrerebbero eliminati.
            return Err(GitError::OutputTooLarge {
                command: LIST.to_owned(),
                limit_bytes: LONGEST_LIST_BYTES,
            });
        }
        Ok(Self::parse(&answer.stdout))
    }

    /// Righe come `<commit><TAB>refs/heads/main`. Il commit di un tag che ha un messaggio sta nella riga dopo.
    pub(crate) fn parse(output: &[u8]) -> Self {
        let mut listed = Self::default();
        for line in output.split(|byte| *byte == b'\n') {
            let mut fields = line.splitn(2, |byte| *byte == b'\t');
            let (Some(object), Some(name)) = (fields.next(), fields.next()) else {
                continue;
            };
            let Some(object) = std::str::from_utf8(object).ok().and_then(ObjectId::parse) else {
                continue;
            };
            if let Some(name) = name.strip_prefix(BRANCHES.as_bytes()) {
                listed.add_branch(name, object.as_commit());
            } else if let Some(name) = name.strip_prefix(TAGS.as_bytes()) {
                listed.add_tag(name, object);
            }
        }
        listed
    }

    fn add_branch(&mut self, name: &[u8], commit: CommitId) {
        if let Some(name) = readable(name) {
            self.branches.insert(name, commit);
        } else {
            self.unreadable.branches.insert(shown(name));
            self.unreadable.files.insert(folded(&as_a_file(name)));
        }
    }

    fn add_tag(&mut self, name: &[u8], object: ObjectId) {
        let (name, is_target) = match name.strip_suffix(TARGET.as_bytes()) {
            Some(name) => (name, true),
            None => (name, false),
        };
        let Some(name) = readable(name) else {
            self.unreadable.tags.insert(shown(name));
            return;
        };
        if is_target {
            if let Some(tag) = self.tags.get_mut(&name) {
                tag.target = object;
            }
        } else {
            let target = object;
            self.tags.insert(name, ListedTag { object, target });
        }
    }

    /// Dimentica i branch che l'utente non vuole ricevere.
    pub fn keep_branches(&mut self, is_wanted: impl Fn(&str) -> bool) {
        self.branches.retain(|name, _| is_wanted(name));
        self.unreadable.branches.retain(|name| is_wanted(name));
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.branches.keys().map(String::as_str)
    }

    pub fn commit_of(&self, name: &str) -> Option<CommitId> {
        self.branches.get(name).copied()
    }

    pub fn tags(&self) -> impl Iterator<Item = (&str, ListedTag)> {
        self.tags.iter().map(|(name, tag)| (name.as_str(), *tag))
    }

    /// Vero se scaricando un branch con un nome che non è testo git scriverebbe proprio questo file.
    pub fn is_invented(&self, name: &str) -> bool {
        self.unreadable.files.contains(&folded(name))
    }
}

fn readable(name: &[u8]) -> Option<String> {
    let name = ReferenceName::parse(std::str::from_utf8(name).ok()?)?;
    Some(name.to_string())
}

/// Come git per Windows ne fa il nome di un file: un byte che non è testo diventa una lettera, o le sue due cifre.
/// `release/1.<0x90>` sarebbe il file di `release/1.90`.
fn as_a_file(name: &[u8]) -> String {
    let mut file = String::new();
    for chunk in name.utf8_chunks() {
        file.push_str(chunk.valid());
        for byte in chunk.invalid() {
            if *byte < 0xa0 {
                let digits = [byte >> 4, byte & 0xf].map(u32::from);
                file.extend(
                    digits
                        .iter()
                        .filter_map(|digit| char::from_digit(*digit, 16)),
                );
            } else {
                file.push(char::from(*byte));
            }
        }
    }
    file
}

fn shown(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

#[cfg(test)]
mod tests {
    use super::{Listed, as_a_file};

    #[test]
    fn every_name_is_read_as_it_is() {
        let id = |digit: &str| digit.repeat(40);
        let lines = [
            (id("a"), "refs/heads/main"),
            (id("b"), "refs/heads/release/1.0"),
            (id("c"), "refs/tags/v1"),
            (id("d"), "refs/tags/v1^{}"),
            (id("e"), "refs/tags/v2"),
            (id("f"), "refs/pull/1/head"),
        ];
        let lines = lines.map(|(object, name)| format!("{object}\t{name}\n"));
        let mut output = lines.concat().into_bytes();
        output.extend(format!("{}\trefs/heads/release/1.", id("9")).bytes());
        output.extend([0x90, b'\n']);
        output.extend(format!("{}\trefs/tags/v\u{a0}9\n", id("8")).bytes());
        output.extend(format!("{}\trefs/tags/a..b\n", id("7")).bytes());
        let listed = Listed::parse(&output);
        assert_eq!(listed.names().collect::<Vec<_>>(), ["main", "release/1.0"]);
        let text = |object: crate::object_id::ObjectId| object.to_string();
        let tags = listed
            .tags()
            .map(|(name, tag)| (name, text(tag.object), text(tag.target)));
        let expected = [
            ("v1", id("c"), id("d")),
            ("v2", id("e"), id("e")),
            ("v\u{a0}9", id("8"), id("8")),
        ];
        assert_eq!(tags.collect::<Vec<_>>(), expected);
        let unreadable = &listed.unreadable;
        assert_eq!(
            unreadable.branches.iter().collect::<Vec<_>>(),
            ["release/1.\u{fffd}"]
        );
        assert_eq!(unreadable.tags.iter().collect::<Vec<_>>(), ["a..b"]);
        assert!(listed.is_invented("release/1.90"));
        assert!(!listed.is_invented("release/1.0"));
    }

    #[test]
    fn a_name_that_is_not_text_becomes_a_file() {
        let expected: [(&[u8], &str); 4] = [
            (b"a\x90b", "a90b"),
            (b"a\xe8", "a\u{e8}"),
            (b"a\xe2\x82/b", "a\u{e2}82/b"),
            ("però".as_bytes(), "però"),
        ];
        for (name, file) in expected {
            assert_eq!(as_a_file(name), file);
        }
    }
}
