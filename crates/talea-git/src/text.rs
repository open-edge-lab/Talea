//! Testi che arrivano da fuori: da chi scrive un commit, da un hook, da un server.

mod passwords;
#[cfg(test)]
mod tests;

pub use self::passwords::{HIDDEN, without_passwords};

/// Primo istante dell'anno 10000: oltre, una data è di sicuro un errore.
const YEAR_10000: i64 = 253_402_300_800;

/// Secondi dal 1970. Una data che manca o è impossibile vale zero, come la mostra git.
pub fn parse_time(text: &str) -> i64 {
    let time = text.trim().parse().ok();
    time.filter(|time| (0..YEAR_10000).contains(time))
        .unwrap_or(0)
}

/// Accorcia un testo senza spezzare un carattere.
pub fn shorten(text: &mut String, longest_bytes: usize) {
    text.truncate(text.floor_char_boundary(longest_bytes));
}

/// Molti programmi colorano ciò che scrivono anche se nessun terminale li ascolta.
pub fn without_terminal_codes(text: &str) -> String {
    const ESCAPE: char = '\u{1b}';
    const BELL: char = '\u{7}';
    let mut plain = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != ESCAPE {
            plain.push(character);
            continue;
        }
        match characters.next() {
            // Colori e movimenti del cursore finiscono con una lettera.
            Some('[') => drop(characters.find(|end| ('@'..='~').contains(end))),
            // Collegamenti e titoli della finestra: `ESC \\` si chiude al giro successivo.
            Some(']') => drop(characters.find(|end| matches!(*end, BELL | ESCAPE))),
            _ => {}
        }
    }
    plain
}
