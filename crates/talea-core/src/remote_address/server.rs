//! Quale server c'è in un indirizzo, e chi ci si collega.
//!
//! Chi prepara un repository può scriverne uno che sembra portare a un server e porta a un altro. Per `ssh` e `git` git
//! decodifica prima tutto l'indirizzo, e una barra scritta come `%2F` fa finire il server lì; poi cerca le parentesi
//! quadre, ovunque siano. E in altri alfabeti ci sono lettere uguali alle nostre.

use super::{LONGEST_ADDRESS, decoded, decoded_bytes, local_folder_in};

/// Dove finisce l'account in ciò che segue `://`, cioè la posizione della sua chiocciola. Niente se non c'è, o se non è
/// certo quale sia il server: nascondendo la parte sbagliata se ne mostrerebbe un altro.
pub fn end_of_account(protocol: &str, rest: &str) -> Option<usize> {
    if !is_decoded_by_git(protocol) {
        return end_of_web_account(rest);
    }
    let server = &rest[..rest.find('/').unwrap_or(rest.len())];
    let (account, server) = server.rsplit_once('@')?;
    let is_clear = account.split(':').all(is_plain) && is_clear_server(server);
    is_clear.then_some(account.len())
}

/// Gli altri, come `https`, li legge una libreria con le regole dei browser.
pub fn is_decoded_by_git(protocol: &str) -> bool {
    ["ssh", "git", "git+ssh", "ssh+git", "file"].contains(&protocol)
}

/// Una password incollata così com'è può contenere una barra, e allora il server sembrerebbe finire lì.
fn end_of_web_account(rest: &str) -> Option<usize> {
    let server = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if let Some(end) = server.rfind('@') {
        return Some(end);
    }
    let (_, port) = server.split_once(':')?;
    if is_port(port) || server.starts_with('[') {
        return None;
    }
    let mut ends = rest.match_indices('@').map(|(end, _)| end);
    ends.find(|end| starts_with_a_server(&rest[end + 1..]))
}

/// Si ferma al primo carattere che un server non può avere: il testo può averlo preparato chi vuole far perdere tempo.
fn starts_with_a_server(text: &str) -> bool {
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || ".-:[]".contains(letter);
    let end = text.find(|letter| !is_part(letter)).unwrap_or(text.len());
    end > 0 && text[end..].chars().next().is_none_or(|next| next == '/')
}

/// Vero se git non andrà dove sembra. Cerca `@[` in tutto l'indirizzo, percorso compreso, e quando lo trova il server,
/// o la cartella, è ciò che segue. È al suo posto solo fra chi si collega e un numero come `[::1]`.
pub fn is_misread_by_git(address: &str) -> bool {
    let (before_path, text) = match address.split_once("://") {
        Some((protocol, _)) if !is_decoded_by_git(protocol) => return false,
        Some(("file", rest)) => {
            // Un nome che non è un testo Talea lo leggerebbe in un altro modo.
            let path = String::from_utf8(decoded_bytes(rest));
            return path.is_err() || path.is_ok_and(|path| is_misread_folder(&path));
        }
        Some((_, rest)) => ("/", decoded(rest)),
        None if local_folder_in(address).is_some() => return is_misread_folder(address),
        // In `me@server:cartella` il server finisce ai due punti.
        None => (":/", address.to_owned()),
    };
    let known = text.split_once("@[").map(|(known, _)| known);
    known.is_some_and(|known| known.contains(|letter: char| before_path.contains(letter)))
}

fn is_misread_folder(path: &str) -> bool {
    path.starts_with('[') || path.contains("@[")
}

/// Vero se si legge senza dubbi a quale server porta un indirizzo, o se porta a una cartella di questo PC.
pub fn has_clear_server(address: &str) -> bool {
    if address.len() > LONGEST_ADDRESS || is_misread_by_git(address) {
        return false;
    }
    if local_folder_in(address).is_some() {
        return true;
    }
    let Some((protocol, rest)) = address.split_once("://") else {
        // In `me@server:cartella` e `[::1]:cartella` il server finisce ai due punti.
        let start = address.find("]:").map_or(0, |end| end + 1);
        let end = address[start..].find(':').map(|end| start + end);
        return end.is_some_and(|end| is_clear_place(&address[..end]));
    };
    let is_protocol = |letter: char| letter.is_ascii_alphanumeric() || "+.-".contains(letter);
    if !protocol.chars().all(is_protocol) {
        return false;
    }
    if is_decoded_by_git(protocol) {
        return is_clear_place(rest.split('/').next().unwrap_or(rest));
    }
    let server = end_of_web_account(rest).map_or(rest, |end| &rest[end + 1..]);
    is_clear_server(server.split(['/', '?', '#']).next().unwrap_or(server))
}

/// Un server, preceduto a volte da chi ci si collega.
fn is_clear_place(place: &str) -> bool {
    let (user, server) = place.split_once('@').unwrap_or(("", place));
    is_plain(user) && is_clear_server(server)
}

/// Un nome, o un numero come `[::1]`, ed eventualmente la porta.
fn is_clear_server(server: &str) -> bool {
    if let Some(rest) = server.strip_prefix('[') {
        let is_number = |byte: u8| byte.is_ascii_hexdigit() || b":.".contains(&byte);
        return rest.split_once(']').is_some_and(|(number, port)| {
            let port = port.strip_prefix(':').unwrap_or(port);
            !number.is_empty() && number.bytes().all(is_number) && is_port(port)
        });
    }
    let (name, port) = server.split_once(':').unwrap_or((server, ""));
    !name.is_empty() && is_plain(name) && is_port(port)
}

fn is_plain(text: &str) -> bool {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"._~+-".contains(&byte);
    text.bytes().all(is_plain)
}

/// Può anche mancare.
fn is_port(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}
