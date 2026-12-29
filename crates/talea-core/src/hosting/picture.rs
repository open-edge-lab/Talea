//! Le immagini delle persone.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::commit_id::CommitId;

/// Lunghezza di un'impronta scritta in esadecimale.
const LENGTH: usize = 32;

/// Immagine di una persona. È un'impronta, non un indirizzo: chi la chiede non sceglie da dove scaricarla.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String")]
pub struct PictureId(String);

#[derive(Debug, Error)]
#[error("it is not the fingerprint of a picture")]
pub struct InvalidPictureId;

impl TryFrom<String> for PictureId {
    type Error = InvalidPictureId;

    fn try_from(text: String) -> Result<Self, InvalidPictureId> {
        let is_digit = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        if text.len() == LENGTH && text.bytes().all(is_digit) {
            Ok(Self(text))
        } else {
            Err(InvalidPictureId)
        }
    }
}

impl PictureId {
    /// Dai primi byte di un'impronta.
    pub fn of(digest: &[u8; LENGTH / 2]) -> Self {
        Self(
            digest
                .iter()
                .fold(String::new(), |text, byte| format!("{text}{byte:02x}")),
        )
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Un'immagine scaricata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: PictureKind,
    pub content: Vec<u8>,
}

/// I formati che un browser sa mostrare. I disegni no: possono contenere altro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PictureKind {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl Picture {
    /// Riconosce un'immagine da come comincia: ciò che dice di essere non conta. Niente se è altro.
    pub fn of(content: Vec<u8>) -> Option<Self> {
        let kind = match content.as_slice() {
            [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => PictureKind::Png,
            [0xff, 0xd8, 0xff, ..] => PictureKind::Jpeg,
            [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => PictureKind::Gif,
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => PictureKind::Webp,
            _ => return None,
        };
        Some(Self { kind, content })
    }
}

/// Immagine di chi ha scritto un commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CommitPicture {
    pub commit: CommitId,
    /// Manca se chi l'ha scritto non ha un account, o se il suo non ha un'immagine.
    pub picture: Option<PictureId>,
}

#[cfg(test)]
mod tests {
    use super::{Picture, PictureId, PictureKind};

    #[test]
    fn a_picture_is_asked_only_by_its_fingerprint() {
        let id = PictureId::of(&[0xab; 16]);
        assert_eq!(id.as_str(), "ab".repeat(16));
        assert_eq!(PictureId::try_from(id.as_str().to_owned()).unwrap(), id);
        for text in [
            "",
            "ab",
            "../../../../../../../../etc/pass",
            &"AB".repeat(16),
        ] {
            assert!(PictureId::try_from(text.to_owned()).is_err(), "{text}");
        }
    }

    #[test]
    fn only_pictures_are_recognised() {
        let kind = |content: &[u8]| Picture::of(content.to_vec()).map(|picture| picture.kind);
        assert_eq!(kind(b"\x89PNG\r\n\x1a\n...."), Some(PictureKind::Png));
        assert_eq!(kind(b"\xff\xd8\xff\xe0"), Some(PictureKind::Jpeg));
        assert_eq!(kind(b"GIF89a.."), Some(PictureKind::Gif));
        assert_eq!(
            kind(b"RIFF\x01\x02\x03\x04WEBPVP8 "),
            Some(PictureKind::Webp)
        );
        for other in [
            &b""[..],
            b"<svg xmlns=",
            b"<html>",
            b"RIFF\x01\x02\x03\x04WAVE",
        ] {
            assert_eq!(kind(other), None);
        }
    }
}
