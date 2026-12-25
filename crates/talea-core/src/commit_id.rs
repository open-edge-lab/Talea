//! Identificatore di un commit.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const SHA1_BYTES: usize = 20;
const SHA256_BYTES: usize = 32;

/// Identificatore completo di un commit: 40 cifre esadecimali con SHA-1, 64 con SHA-256.
///
/// In memoria è binario, perché di una storia lunga se ne tengono molti; fuori da qui è testo.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub enum CommitId {
    Sha1([u8; SHA1_BYTES]),
    Sha256([u8; SHA256_BYTES]),
}

#[derive(Debug, Error)]
#[error("a commit id has 40 or 64 lowercase hexadecimal digits")]
pub struct InvalidCommitId;

impl CommitId {
    /// Accetta solo un identificatore completo e scritto come lo scrive git.
    pub fn parse(value: &str) -> Option<Self> {
        decode(value)
            .map(Self::Sha1)
            .or_else(|| decode(value).map(Self::Sha256))
    }

    fn bytes(&self) -> &[u8] {
        match self {
            Self::Sha1(bytes) => bytes,
            Self::Sha256(bytes) => bytes,
        }
    }
}

fn decode<const BYTES: usize>(value: &str) -> Option<[u8; BYTES]> {
    let (pairs, rest) = value.as_bytes().as_chunks::<2>();
    if pairs.len() != BYTES || !rest.is_empty() {
        return None;
    }
    let mut bytes = [0; BYTES];
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
        *byte = digit(*high)? << 4 | digit(*low)?;
    }
    Some(bytes)
}

fn digit(character: u8) -> Option<u8> {
    match character {
        b'0'..=b'9' => Some(character - b'0'),
        b'a'..=b'f' => Some(character - b'a' + 10),
        _ => None,
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.bytes()
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

impl fmt::Debug for CommitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl From<CommitId> for String {
    fn from(id: CommitId) -> Self {
        id.to_string()
    }
}

impl TryFrom<String> for CommitId {
    type Error = InvalidCommitId;

    fn try_from(value: String) -> Result<Self, InvalidCommitId> {
        Self::parse(&value).ok_or(InvalidCommitId)
    }
}

#[cfg(test)]
mod tests {
    use super::CommitId;

    #[test]
    fn only_full_lowercase_hashes_are_accepted() {
        assert!(CommitId::parse(&"a1".repeat(20)).is_some());
        assert!(CommitId::parse(&"a1".repeat(32)).is_some());
        for wrong in [
            "",
            "HEAD",
            "a1b2c3d",
            &"A1".repeat(20),
            &"g1".repeat(20),
            &"a1".repeat(21),
            &format!("{}a", "a1".repeat(20)),
        ] {
            assert!(CommitId::parse(wrong).is_none(), "{wrong:?}");
        }
    }

    #[test]
    fn text_is_the_same_after_a_round_trip() {
        for text in ["0f".repeat(20), "e9".repeat(32)] {
            let id = CommitId::parse(&text).unwrap();
            assert_eq!(id.to_string(), text);
            assert_eq!(serde_json::to_value(id).unwrap(), text);
            assert_eq!(serde_json::from_value::<CommitId>(text.into()).unwrap(), id);
        }
    }
}
