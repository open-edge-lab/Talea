//! Lettura di `git status --porcelain=v2 -z`.
//!
//! Il formato è descritto in <https://git-scm.com/docs/git-status#_porcelain_format_version_2>.

use talea_core::{
    ChangeKind, CommitId, ConflictKind, ConflictedFile, FileChange, Head, Upstream, WorkTreeStatus,
};
use thiserror::Error;

/// Numero di campi di ogni tipo di riga, percorso compreso e tipo di riga escluso.
const CHANGED_FIELDS: usize = 8;
const RENAMED_FIELDS: usize = 9;
const CONFLICTED_FIELDS: usize = 10;

#[derive(Debug, Error, PartialEq, Eq)]
pub(super) enum StatusParseError {
    #[error("missing header {0}")]
    MissingHeader(&'static str),
    #[error("invalid header {0:?}")]
    InvalidHeader(String),
    #[error("invalid record {0:?}")]
    InvalidRecord(String),
}

/// Riga di un file che non rispetta il formato; chi legge la riga aggiunge il testo.
#[derive(Debug)]
struct Malformed;

pub(super) fn parse(output: &[u8]) -> Result<WorkTreeStatus, StatusParseError> {
    let mut headers = Headers::default();
    let mut files = Files::default();
    let mut records = output
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty());
    while let Some(record) = records.next() {
        let record = String::from_utf8_lossy(record);
        if let Some(header) = record.strip_prefix("# ") {
            headers.read(header)?;
        } else {
            let mut next_path = || {
                records
                    .next()
                    .map(|path| String::from_utf8_lossy(path).into())
            };
            files
                .read(&record, &mut next_path)
                .map_err(|Malformed| StatusParseError::InvalidRecord(record.into_owned()))?;
        }
    }
    Ok(WorkTreeStatus {
        head: headers.head()?,
        upstream: headers.upstream(),
        stash_count: headers.stash_count,
        // Non fa parte di questa risposta di git.
        paused: None,
        staged: files.staged,
        unstaged: files.unstaged,
        untracked: files.untracked,
        conflicted: files.conflicted,
        resolved: Vec::new(),
    })
}

#[derive(Default)]
struct Headers {
    commit: Option<String>,
    branch: Option<String>,
    upstream: Option<String>,
    divergence: Option<(u32, u32)>,
    stash_count: u32,
}

impl Headers {
    fn read(&mut self, header: &str) -> Result<(), StatusParseError> {
        let invalid = || StatusParseError::InvalidHeader(header.to_owned());
        let (name, value) = header.split_once(' ').ok_or_else(invalid)?;
        match name {
            "branch.oid" => self.commit = Some(value.to_owned()),
            "branch.head" => self.branch = Some(value.to_owned()),
            "branch.upstream" => self.upstream = Some(value.to_owned()),
            "branch.ab" => self.divergence = Some(parse_divergence(value).ok_or_else(invalid)?),
            "stash" => self.stash_count = value.parse().map_err(|_| invalid())?,
            // Il formato chiede di ignorare le intestazioni aggiunte da versioni future.
            _ => {}
        }
        Ok(())
    }

    fn head(&self) -> Result<Head, StatusParseError> {
        let commit = self
            .commit
            .as_deref()
            .ok_or(StatusParseError::MissingHeader("branch.oid"))?;
        let branch = self
            .branch
            .as_deref()
            .ok_or(StatusParseError::MissingHeader("branch.head"))?;
        if commit == "(initial)" {
            return Ok(Head::Unborn {
                name: branch.to_owned(),
            });
        }
        let commit = CommitId::parse(commit)
            .ok_or_else(|| StatusParseError::InvalidHeader(commit.to_owned()))?;
        Ok(match branch {
            "(detached)" => Head::Detached { commit },
            name => Head::Branch {
                name: name.to_owned(),
                commit,
            },
        })
    }

    fn upstream(&self) -> Option<Upstream> {
        let name = self.upstream.clone()?;
        Some(match self.divergence {
            Some((ahead, behind)) => Upstream::Tracked {
                name,
                ahead,
                behind,
            },
            None => Upstream::Gone { name },
        })
    }
}

/// Legge `+<avanti> -<indietro>`.
fn parse_divergence(value: &str) -> Option<(u32, u32)> {
    let (ahead, behind) = value.split_once(' ')?;
    let ahead = ahead.strip_prefix('+')?.parse().ok()?;
    let behind = behind.strip_prefix('-')?.parse().ok()?;
    Some((ahead, behind))
}

#[derive(Default)]
struct Files {
    staged: Vec<FileChange>,
    unstaged: Vec<FileChange>,
    untracked: Vec<String>,
    conflicted: Vec<ConflictedFile>,
}

impl Files {
    /// Aggiunge il file descritto da una riga.
    ///
    /// Rinomini e copie occupano due righe: `next_path` legge la seconda, con il percorso di
    /// partenza.
    fn read(
        &mut self,
        record: &str,
        next_path: &mut dyn FnMut() -> Option<String>,
    ) -> Result<(), Malformed> {
        let (kind, fields) = record.split_once(' ').ok_or(Malformed)?;
        match kind {
            "1" => self.add_changed(split_path(fields, CHANGED_FIELDS)?, None),
            "2" => {
                let original = next_path().ok_or(Malformed)?;
                self.add_changed(split_path(fields, RENAMED_FIELDS)?, Some(&original))
            }
            "u" => {
                let (codes, path) = split_path(fields, CONFLICTED_FIELDS)?;
                let conflict = parse_conflict(codes)?;
                self.conflicted.push(ConflictedFile {
                    path: path.to_owned(),
                    conflict,
                });
                Ok(())
            }
            "?" => {
                self.untracked.push(fields.to_owned());
                Ok(())
            }
            _ => Err(Malformed),
        }
    }

    fn add_changed(
        &mut self,
        ([staged, unstaged], path): ([u8; 2], &str),
        original: Option<&str>,
    ) -> Result<(), Malformed> {
        let staged = parse_change(staged, original)?;
        let unstaged = parse_change(unstaged, original)?;
        let change_of = |change| FileChange {
            path: path.to_owned(),
            change,
        };
        self.staged.extend(staged.map(change_of));
        self.unstaged.extend(unstaged.map(change_of));
        Ok(())
    }
}

/// Separa le due lettere di stato dal percorso, che è l'ultimo campo e può contenere spazi.
fn split_path(fields: &str, field_count: usize) -> Result<([u8; 2], &str), Malformed> {
    let fields: Vec<&str> = fields.splitn(field_count, ' ').collect();
    match fields.as_slice() {
        [codes, .., path] if fields.len() == field_count && !path.is_empty() => {
            let codes = codes.as_bytes().try_into().map_err(|_| Malformed)?;
            Ok((codes, path))
        }
        _ => Err(Malformed),
    }
}

/// Traduce la lettera di un lato; `None` se quel lato non ha modifiche.
fn parse_change(code: u8, original: Option<&str>) -> Result<Option<ChangeKind>, Malformed> {
    Ok(Some(match (code, original) {
        (b'.', _) => return Ok(None),
        (b'A', _) => ChangeKind::Added,
        (b'M', _) => ChangeKind::Modified,
        (b'D', _) => ChangeKind::Deleted,
        (b'T', _) => ChangeKind::TypeChanged,
        (b'R', Some(from)) => ChangeKind::Renamed {
            from: from.to_owned(),
        },
        (b'C', Some(from)) => ChangeKind::Copied {
            from: from.to_owned(),
        },
        _ => return Err(Malformed),
    }))
}

fn parse_conflict(codes: [u8; 2]) -> Result<ConflictKind, Malformed> {
    Ok(match &codes {
        b"UU" => ConflictKind::BothModified,
        b"AA" => ConflictKind::BothAdded,
        b"DD" => ConflictKind::BothDeleted,
        b"AU" => ConflictKind::AddedByUs,
        b"UA" => ConflictKind::AddedByThem,
        b"DU" => ConflictKind::DeletedByUs,
        b"UD" => ConflictKind::DeletedByThem,
        _ => return Err(Malformed),
    })
}

#[cfg(test)]
mod tests;
