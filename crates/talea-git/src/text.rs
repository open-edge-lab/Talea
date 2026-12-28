//! Testi che arrivano da fuori: da chi scrive un commit, da un hook, da un server.

use talea_core::end_of_account;

/// Al posto di un segreto.
const HIDDEN: &str = "***";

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
        // Una password può contenere anche delle virgolette.
        let address = &after[..after.find(char::is_whitespace).unwrap_or(after.len())];
        rest = after;
        if let Some(end) = end_of_account(address) {
            let is_secret = address[..end].contains(':') || !before.ends_with("ssh://");
            if is_secret {
                safe.push_str(HIDDEN);
                rest = &after[end..];
            }
        }
        let is_end = |character: char| character.is_whitespace() || "'\"".contains(character);
        let address = &rest[..rest.find(is_end).unwrap_or(rest.len())];
        if let Some((place, query)) = address.split_once('?')
            && !query.is_empty()
        {
            safe.push_str(place);
            safe.push('?');
            safe.push_str(HIDDEN);
            rest = &rest[address.len()..];
        }
    }
    safe.push_str(rest);
    safe
}

#[cfg(test)]
mod tests {
    use super::{parse_time, shorten, without_passwords, without_terminal_codes};

    #[test]
    fn impossible_dates_become_the_first_one() {
        assert_eq!(parse_time("1700000000"), 1_700_000_000);
        for wrong in ["", "-1", "9999999999999", "99999999999999999999", "x"] {
            assert_eq!(parse_time(wrong), 0, "{wrong:?}");
        }
    }

    #[test]
    fn text_is_cut_between_two_characters() {
        let mut text = "però 🌱".to_owned();
        shorten(&mut text, 8);
        assert_eq!(text, "però ");
        shorten(&mut text, 100);
        assert_eq!(text, "però ");
    }

    #[test]
    fn colors_are_removed_and_text_is_kept() {
        let colored = "\u{1b}[31;1m✖ 2 errors\u{1b}[0m in [src]\u{1b}[K\n\u{1b}[?25hdone";
        assert_eq!(without_terminal_codes(colored), "✖ 2 errors in [src]\ndone");
        let titled = "a\u{1b}]0;title\u{7}b\u{1b}(Bc";
        assert_eq!(without_terminal_codes(titled), "abBc");
        assert_eq!(without_terminal_codes("cut \u{1b}[3"), "cut ");
    }

    #[test]
    fn passwords_and_tokens_are_hidden() {
        for (text, safe) in [
            (
                "https://me:secret@example.com/a.git",
                "https://***@example.com/a.git",
            ),
            (
                "https://ghp_token@example.com/a",
                "https://***@example.com/a",
            ),
            ("https://me:p@ss@example.com", "https://***@example.com"),
            (
                "'https://me:it's\\\"<>@example.com'",
                "'https://***@example.com'",
            ),
            ("ssh://git@example.com/a.git", "ssh://git@example.com/a.git"),
            ("ssh://git:secret@example.com/a", "ssh://***@example.com/a"),
            ("https://example.com/@me", "https://example.com/@me"),
            ("git@example.com:me/a.git", "git@example.com:me/a.git"),
            (
                "unable to access 'https://a:b@c/': 403, see http://x:y@z",
                "unable to access 'https://***@c/': 403, see http://***@z",
            ),
            // Incollata così com'è, senza scrivere la barra come `%2F`.
            (
                "https://me:sec/ret@example.com/@team",
                "https://***@example.com/@team",
            ),
            (
                "'https://example.com/a.git?private_token=secret': 403",
                "'https://example.com/a.git?***': 403",
            ),
            (
                "https://example.com:8443/a@b",
                "https://example.com:8443/a@b",
            ),
            (
                "is it https://example.com/a?",
                "is it https://example.com/a?",
            ),
            ("topic", "topic"),
            ("://", "://"),
        ] {
            assert_eq!(without_passwords(text), safe);
        }
    }
}
