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

#[cfg(test)]
mod tests {
    use super::{parse_time, shorten};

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
}
