//! Testi che arrivano da fuori: da chi scrive un commit, da un hook, da un server.

#[cfg(test)]
mod tests;

use talea_core::{LONGEST_ADDRESS, end_of_account, is_decoded_by_git};

/// Al posto di un segreto.
pub const HIDDEN: &str = "***";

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

/// Nasconde nome e password dagli indirizzi, come `https://nome:password@server`, e ciò che segue un punto
/// interrogativo: lì certi servizi vogliono un token. Un token può stare anche da solo, al posto del nome; quello di
/// `ssh://git@server` invece non è un segreto.
pub fn without_passwords(text: &str) -> String {
    const SCHEME_END: &str = "://";
    let mut safe = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(SCHEME_END) {
        let (before, after) = rest.split_at(found + SCHEME_END.len());
        safe.push_str(before);
        let is_part = |letter: char| letter.is_ascii_alphanumeric() || "+.-".contains(letter);
        let protocol = before[..found].rsplit(|letter| !is_part(letter));
        let protocol = protocol.map(str::to_ascii_lowercase).next();
        let protocol = protocol.unwrap_or_default();
        let is_end = |character: char| character.is_whitespace() || "'\"".contains(character);
        // Non oltre: un testo preparato apposta terrebbe Talea occupata per ore.
        let near = &after[..after.floor_char_boundary(LONGEST_ADDRESS)];
        // In `https` una password può contenere anche delle virgolette.
        let end = if is_decoded_by_git(&protocol) {
            near.find(is_end)
        } else {
            near.find(char::is_whitespace)
        };
        let address = &near[..end.unwrap_or(near.len())];
        rest = after;
        let mut place = address;
        if let Some(end) = end_of_account(&protocol, address)
            && (protocol != "ssh" || address[..end].contains(':'))
        {
            safe.push_str(HIDDEN);
            (rest, place) = (&after[end..], &address[end..]);
        }
        let place = place.split(is_end).next().unwrap_or(place);
        if let Some((place, query)) = place.split_once('?')
            && !query.is_empty()
            && !is_decoded_by_git(&protocol)
        {
            safe.push_str(place);
            safe.push('?');
            safe.push_str(HIDDEN);
            rest = &rest[rest.find(is_end).unwrap_or(rest.len())..];
        }
    }
    safe.push_str(rest);
    safe
}
