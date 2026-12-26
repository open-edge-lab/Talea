//! Testi e date che chi scrive un commit può scegliere a piacere.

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

#[cfg(test)]
mod tests {
    use super::{parse_time, shorten, without_terminal_codes};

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
}
