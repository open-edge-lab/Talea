//! Testi che non sono in UTF-8: si leggono come Windows-1252, dove ogni byte ha il suo carattere.

use talea_core::TextEncoding;

/// Caratteri dei byte da 0x80 a 0x9F. I cinque che Windows-1252 non usa restano com'erano, così nessuno si confonde con
/// un altro. Tutti gli altri byte hanno il carattere con lo stesso numero.
const SPECIAL: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];
const FIRST_SPECIAL: u8 = 0x80;

/// La stessa per tutti: il risultato ne può avere una sola.
pub fn encoding_of<'a>(mut contents: impl Iterator<Item = &'a [u8]>) -> TextEncoding {
    if contents.all(|content| std::str::from_utf8(content).is_ok()) {
        TextEncoding::Utf8
    } else {
        TextEncoding::Windows1252
    }
}

pub fn decode(content: &[u8], encoding: TextEncoding) -> String {
    match encoding {
        TextEncoding::Utf8 => String::from_utf8_lossy(content).into_owned(),
        TextEncoding::Windows1252 => content.iter().copied().map(decode_byte).collect(),
    }
}

/// Niente se contiene un carattere che in quella codifica non si può scrivere.
pub fn encode(text: &str, encoding: TextEncoding) -> Option<Vec<u8>> {
    match encoding {
        TextEncoding::Utf8 => Some(text.as_bytes().to_vec()),
        TextEncoding::Windows1252 => text.chars().map(encode_char).collect(),
    }
}

fn decode_byte(byte: u8) -> char {
    let special = byte.checked_sub(FIRST_SPECIAL).map(usize::from);
    let special = special.and_then(|index| SPECIAL.get(index));
    special.copied().unwrap_or(char::from(byte))
}

fn encode_char(character: char) -> Option<u8> {
    if let Some(index) = SPECIAL.iter().position(|special| *special == character) {
        return u8::try_from(index).ok()?.checked_add(FIRST_SPECIAL);
    }
    let byte = u8::try_from(u32::from(character)).ok()?;
    // Il carattere con lo stesso numero di un byte speciale non è quello che il byte vuol dire.
    (decode_byte(byte) == character).then_some(byte)
}

#[cfg(test)]
mod tests {
    use talea_core::TextEncoding;

    use super::{decode, encode, encoding_of};

    #[test]
    fn every_byte_comes_back_as_it_was() {
        let all: Vec<u8> = (0..=u8::MAX).collect();
        let text = decode(&all, TextEncoding::Windows1252);
        assert_eq!(text.chars().count(), 256);
        assert_eq!(encode(&text, TextEncoding::Windows1252), Some(all));
    }

    #[test]
    fn accents_are_read_and_impossible_characters_refused() {
        let old = TextEncoding::Windows1252;
        assert_eq!(decode(b"perch\xe9 \x80 5", old), "perché € 5");
        assert_eq!(encode("più “forte”", old).unwrap(), b"pi\xf9 \x93forte\x94");
        for impossible in ["漢", "→", "\u{80}"] {
            assert_eq!(encode(impossible, old), None, "{impossible}");
        }
        assert_eq!(encode("漢", TextEncoding::Utf8).unwrap(), "漢".as_bytes());
    }

    #[test]
    fn one_old_version_is_enough() {
        let of = |contents: &[&'static [u8]]| encoding_of(contents.iter().copied());
        assert_eq!(of(&["perché".as_bytes(), b"a"]), TextEncoding::Utf8);
        assert_eq!(
            of(&["perché".as_bytes(), b"\xe9"]),
            TextEncoding::Windows1252
        );
    }
}
