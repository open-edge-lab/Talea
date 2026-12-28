//! Nomi, password e token scritti dentro un indirizzo.
//!
//! Il testo può averlo preparato chi vuole tenere Talea occupata: di ogni carattere si guarda poche volte che cos'è.

use talea_core::{end_of_account, is_decoded_by_git};

/// Al posto di un segreto.
pub const HIDDEN: &str = "***";

const SCHEME_END: &str = "://";

/// Quanto può essere lunga una password che contiene una barra, incollata senza scriverla come `%2F`.
const LONGEST_SEARCH: usize = 512;

/// Nasconde nome e password dagli indirizzi, come `https://nome:password@server`, e ciò che segue un punto
/// interrogativo: lì certi servizi vogliono un token. Un token può stare anche da solo, al posto del nome; quello di
/// `ssh://git@server` invece non è un segreto.
pub fn without_passwords(text: &str) -> String {
    without_queries(&without_accounts(text))
}

fn without_accounts(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(SCHEME_END) {
        let (before, after) = rest.split_at(found + SCHEME_END.len());
        safe.push_str(before);
        rest = after;
        let protocol = protocol_before(&before[..found]);
        let secret = if is_decoded_by_git(&protocol) {
            find_account(&protocol, after)
        } else {
            find_web_account(&protocol, after)
        };
        if let Some(end) = secret {
            safe.push_str(HIDDEN);
            rest = &after[end..];
        }
    }
    safe.push_str(rest);
    safe
}

/// Che cosa precede `://`.
fn protocol_before(text: &str) -> String {
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || "+.-".contains(letter);
    let protocol = text.rsplit(|letter| !is_part(letter)).next();
    protocol.unwrap_or_default().to_ascii_lowercase()
}

/// Dove finisce ciò che va nascosto.
fn find_account(protocol: &str, after: &str) -> Option<usize> {
    let is_end = |letter: char| letter == '/' || is_around_an_address(letter);
    let place = after.split(is_end).next().unwrap_or(after);
    let end = end_of_account(protocol, place)?;
    (protocol != "ssh" || place[..end].contains(':')).then_some(end)
}

/// Come [`find_account`], per gli indirizzi che git affida a una libreria. In questi una password può contenere anche delle
/// virgolette.
fn find_web_account(protocol: &str, after: &str) -> Option<usize> {
    let is_end = |letter: char| "/?#".contains(letter) || letter.is_whitespace();
    let place = after.split(is_end).next().unwrap_or(after);
    let is_port = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let port = place.split_once(':').map(|(_, port)| port);
    if place.contains('@') || place.starts_with('[') || port.is_none_or(is_port) {
        return end_of_account(protocol, place);
    }
    // Ciò che segue i due punti non è una porta: può essere l'inizio di una password.
    let near = &after[..after.floor_char_boundary(place.len() + LONGEST_SEARCH)];
    let address = near.split(char::is_whitespace).next().unwrap_or(near);
    let is_cut = address.len() == near.len() && near.len() < after.len();
    let whole = || after.find(char::is_whitespace).unwrap_or(after.len());
    // Se non si sa dove finisce si nasconde tutto.
    end_of_account(protocol, address).or_else(|| is_cut.then(whole))
}

/// Ciò che segue un punto interrogativo, negli indirizzi che git affida a una libreria.
fn without_queries(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for part in text.split_inclusive(is_around_an_address) {
        let word = part.trim_end_matches(is_around_an_address);
        let shown = find_query(word).unwrap_or(word.len());
        safe.push_str(&word[..shown]);
        if shown < word.len() {
            safe.push_str(HIDDEN);
        }
        safe.push_str(&part[word.len()..]);
    }
    safe
}

/// Dove comincia, dopo il punto interrogativo.
fn find_query(word: &str) -> Option<usize> {
    let mut start = 0;
    loop {
        let found = start + word[start..].find(SCHEME_END)?;
        start = found + SCHEME_END.len();
        if !is_decoded_by_git(&protocol_before(&word[..found])) {
            return Some(start + word[start..].find('?')? + 1);
        }
    }
}

/// Uno spazio, o le virgolette fra cui lo scrive un messaggio.
fn is_around_an_address(letter: char) -> bool {
    letter.is_whitespace() || "'\"".contains(letter)
}
