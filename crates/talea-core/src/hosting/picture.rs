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
        let (width, height) = size_of(kind, &content)?;
        let is_small = [width, height]
            .iter()
            .all(|side| (1..=LARGEST_SIDE).contains(side));
        is_small.then_some(Self { kind, content })
    }
}

/// Un'immagine di pochi KB, aperta, può occupare gigabyte: conta la misura, che sta fra i primi byte. Quelle delle persone
/// si chiedono di 64 punti, ma non tutti i server le rimpiccioliscono.
const LARGEST_SIDE: u32 = 1024;

/// Larghezza e altezza. Niente se non sono dove dovrebbero.
fn size_of(kind: PictureKind, content: &[u8]) -> Option<(u32, u32)> {
    let byte = |at: usize| content.get(at).copied().map(u32::from);
    let little = |at: usize| Some(byte(at)? | byte(at + 1)? << 8);
    let big = |at: usize| Some(byte(at)? << 8 | byte(at + 1)?);
    match kind {
        PictureKind::Png => {
            let side = |at: usize| Some(big(at)? << 16 | big(at + 2)?);
            Some((side(16)?, side(20)?))
        }
        PictureKind::Gif => Some((little(6)?, little(8)?)),
        PictureKind::Webp => match content.get(12..16)? {
            b"VP8 " => Some((little(26)? & 0x3fff, little(28)? & 0x3fff)),
            b"VP8L" => {
                let sides = little(21)? | little(23)? << 16;
                Some(((sides & 0x3fff) + 1, (sides >> 14 & 0x3fff) + 1))
            }
            b"VP8X" => {
                let side = |at: usize| Some((little(at)? | byte(at + 2)? << 16) + 1);
                Some((side(24)?, side(27)?))
            }
            _ => None,
        },
        PictureKind::Jpeg => size_of_jpeg(content),
    }
}

/// Un JPEG è una serie di parti, ognuna con il suo tipo e la sua lunghezza. La misura sta in quella che comincia
/// l'immagine.
fn size_of_jpeg(content: &[u8]) -> Option<(u32, u32)> {
    let mut rest = content.get(2..)?;
    loop {
        let [0xff, kind, high, low, inside @ ..] = rest else {
            return None;
        };
        if *kind == 0xff {
            // Fra una parte e l'altra può esserci del riempimento.
            rest = &rest[1..];
            continue;
        }
        // Queste tre hanno un numero simile, ma sono altro.
        if (0xc0..=0xcf).contains(kind) && ![0xc4, 0xc8, 0xcc].contains(kind) {
            let [_, height @ .., _] = inside.get(..6)? else {
                return None;
            };
            let side = |at: usize| u32::from(height[at]) << 8 | u32::from(height[at + 1]);
            return Some((side(2), side(0)));
        }
        let length = usize::from(*high) << 8 | usize::from(*low);
        rest = inside.get(length.checked_sub(2)?..)?;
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

    /// L'inizio di un'immagine di 64 punti per 1024, in ogni formato.
    fn beginnings() -> [(PictureKind, Vec<u8>); 6] {
        let webp = |rest: &[u8]| [&b"RIFF\x01\x02\x03\x04WEBP"[..], rest].concat();
        [
            (
                PictureKind::Png,
                b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x40\0\0\x04\0".to_vec(),
            ),
            (PictureKind::Gif, b"GIF89a\x40\0\0\x04".to_vec()),
            (
                PictureKind::Jpeg,
                b"\xff\xd8\xff\xe0\0\x04ab\xff\xff\xc4\0\x02\xff\xc2\0\x11\x08\x04\0\0\x40\x03"
                    .to_vec(),
            ),
            (
                PictureKind::Webp,
                webp(b"VP8 \x01\0\0\0abc\x9d\x01\x2a\x40\0\0\x04"),
            ),
            // Larghezza e altezza meno uno, in 14 cifre binarie ciascuna.
            (PictureKind::Webp, webp(b"VP8L\x01\0\0\0\x2f\x3f\xc0\xff\0")),
            (
                PictureKind::Webp,
                webp(b"VP8X\x0a\0\0\0\0\0\0\0\x3f\0\0\xff\x03\0"),
            ),
        ]
    }

    #[test]
    fn only_pictures_are_recognised() {
        let kind = |content: &[u8]| Picture::of(content.to_vec()).map(|picture| picture.kind);
        for (expected, content) in beginnings() {
            assert_eq!(super::size_of(expected, &content), Some((64, 1024)));
            assert_eq!(kind(&content), Some(expected));
            for end in 0..content.len() {
                // Un pezzo solo non dice quanto è grande, o non dice nemmeno che cos'è.
                kind(&content[..end]);
            }
            assert_eq!(kind(&content[..content.len() / 2]), None);
        }
        for other in [
            &b""[..],
            b"<svg xmlns=",
            b"<html>",
            b"RIFF\x01\x02\x03\x04WAVE",
        ] {
            assert_eq!(kind(other), None);
        }
    }

    /// Pochi byte possono promettere un'immagine enorme.
    #[test]
    fn a_picture_that_would_fill_the_memory_is_refused() {
        let png = |width: u32, height: u32| {
            let start = &b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR"[..];
            Picture::of([start, &width.to_be_bytes(), &height.to_be_bytes()].concat())
        };
        assert!(png(1024, 1024).is_some());
        for (width, height) in [(1025, 1), (1, 60_000), (0, 64), (u32::MAX, u32::MAX)] {
            assert!(png(width, height).is_none(), "{width} {height}");
        }
    }
}
