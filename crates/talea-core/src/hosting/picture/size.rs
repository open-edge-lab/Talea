//! Quanto è grande un'immagine, da ciò che c'è scritto all'inizio. Chi la prepara può mentire: conta la misura con cui
//! la aprirebbe un browser.

use super::PictureKind;

/// Larghezza e altezza. Niente se non sono dove dovrebbero.
pub(super) fn size_of(kind: PictureKind, content: &[u8]) -> Option<(u32, u32)> {
    let byte = |at: usize| content.get(at).copied().map(u32::from);
    let little = |at: usize| Some(byte(at)? | byte(at + 1)? << 8);
    let big = |at: usize| Some(byte(at)? << 8 | byte(at + 1)?);
    match kind {
        // La misura sta nella prima parte, che è sempre questa.
        PictureKind::Png if content.get(12..16)? != b"IHDR" => None,
        PictureKind::Png => {
            let side = |at: usize| Some(big(at)? << 16 | big(at + 2)?);
            Some((side(16)?, side(20)?))
        }
        PictureKind::Gif => size_of_gif(content),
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

/// Un GIF dice quanto è grande lo schermo, ma un browser lo allarga se la prima immagine ne esce.
fn size_of_gif(content: &[u8]) -> Option<(u32, u32)> {
    let side = |part: &[u8], at: usize| {
        let bytes = part.get(at..at + 2)?;
        Some(u32::from(bytes[0]) | u32::from(bytes[1]) << 8)
    };
    let colors = |flags: u8| match flags & 0x80 {
        0 => 0,
        _ => 3 << ((flags & 7) + 1),
    };
    let screen = content.get(6..13)?;
    let mut rest = content.get(13 + colors(screen[4])..)?;
    loop {
        match rest {
            [0x2c, image @ ..] => {
                let right = side(image, 0)? + side(image, 4)?;
                let bottom = side(image, 2)? + side(image, 6)?;
                return Some((side(screen, 0)?.max(right), side(screen, 2)?.max(bottom)));
            }
            // Un'aggiunta: dopo il suo tipo ci sono dei blocchi, ognuno con la sua lunghezza. L'ultimo è vuoto.
            [0x21, _, blocks @ ..] => {
                rest = blocks;
                loop {
                    let (length, block) = rest.split_first()?;
                    rest = block.get(usize::from(*length)..)?;
                    if *length == 0 {
                        break;
                    }
                }
            }
            _ => return None,
        }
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
        // Queste non hanno una lunghezza, e prima della misura non servono: chi le mette vuole che si guardi altrove.
        if matches!(kind, 0x00 | 0x01 | 0xd0..=0xd9) {
            return None;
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
