//! Indirizzi in cui si trova un repository.

mod server;
#[cfg(test)]
mod tests;

use std::fmt;

use schemars::JsonSchema;
use serde::Deserialize;
use thiserror::Error;

pub use self::server::{end_of_account, has_clear_server, is_decoded_by_git, is_misread_by_git};
use crate::network_question::SecretText;

/// In un indirizzo vero ci stanno anche i token più lunghi.
pub const LONGEST_ADDRESS: usize = 2048;

/// Indirizzo di un repository, come `https://github.com/team/app.git`, `git@github.com:team/app.git` o una cartella.
///
/// Non può sembrare un'opzione, e non può essere un comando: git ne avvierebbe uno per `ext::sh -c …`. Può contenere
/// una password, quindi non si mostra e non finisce nei log.
#[derive(Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(try_from = "String")]
pub struct RemoteAddress(String);

#[derive(Debug, Error)]
#[error("this is not the address of a repository")]
pub struct InvalidRemoteAddress;

impl RemoteAddress {
    pub fn parse(text: &str) -> Option<Self> {
        // Incollandolo restano spesso degli spazi.
        let text = text.trim();
        let is_valid = !text.is_empty()
            && text.len() <= LONGEST_ADDRESS
            && !text.starts_with('-')
            && !text.contains(char::is_control)
            && !names_a_program(text);
        is_valid.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Separa la password da un indirizzo come `https://me:secret@example.com/app.git`. Nella configurazione la
    /// leggerebbe chiunque apra il file, e finirebbe fra gli argomenti dei programmi che si collegano. Con `ssh` non
    /// servirebbe a nulla, e si toglie soltanto.
    pub fn without_password(self) -> (Self, Option<WrittenAccount>) {
        let Some((protocol, rest)) = self.0.split_once("://") else {
            return (self, None);
        };
        let Some(end) = end_of_account(protocol, rest) else {
            return (self, None);
        };
        let (account, server) = (&rest[..end], &rest[end + 1..]);
        let Some((user, password)) = account.split_once(':') else {
            return (self, None);
        };
        let host = server.split(['/', '?', '#']).next().unwrap_or(server);
        let written = WrittenAccount {
            protocol: protocol.to_owned(),
            host: host.to_owned(),
            user: decoded(user),
            password: SecretText::new(decoded(password)),
        };
        let is_useful = ["http", "https"].contains(&protocol) && !written.user.is_empty();
        let at = if user.is_empty() { "" } else { "@" };
        let address = Self(format!("{protocol}://{user}{at}{server}"));
        (address, is_useful.then_some(written))
    }
}

/// Account scritto dentro un indirizzo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenAccount {
    pub protocol: String,
    /// Server ed eventuale porta.
    pub host: String,
    pub user: String,
    pub password: SecretText,
}

/// Cartella di questo PC a cui porta un indirizzo. Niente se per arrivarci ci si collega a un server. La regola è
/// quella di git, e il percorso può essere relativo alla cartella di lavoro.
pub fn local_folder_in(address: &str) -> Option<String> {
    if let Some((protocol, rest)) = address.split_once("://") {
        if protocol != "file" {
            return None;
        }
        let path = decoded(rest);
        // `file:///C:/app` e `file://C:/app` portano allo stesso posto.
        let without_slash = path.strip_prefix('/').filter(|path| has_drive(path));
        return Some(match without_slash {
            Some(path) => path.to_owned(),
            None if path.starts_with('/') || has_drive(&path) => path,
            // `file://server/app` porta su un altro computer. Fuori da Windows invece git ignora il server.
            None if cfg!(windows) => format!("//{path}"),
            None => format!("/{}", path.split_once('/').map_or("", |(_, path)| path)),
        });
    }
    // In `server:cartella` i due punti vengono prima di ogni barra, in `C:/cartella` anche.
    let is_on_a_server = address
        .split('/')
        .next()
        .is_some_and(|start| start.contains(':'));
    (!is_on_a_server || has_drive(address)).then(|| address.to_owned())
}

/// Vero per un percorso come `C:\\app`. Solo su Windows: altrove `C:app` è una cartella del server `C`.
fn has_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    cfg!(windows) && bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Il testo con i caratteri scritti come `%40` al loro posto.
fn decoded(text: &str) -> String {
    String::from_utf8_lossy(&decoded_bytes(text)).into_owned()
}

/// Come fa git, che lascia com'è ciò che non capisce, e anche `%00`.
fn decoded_bytes(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut position = 0;
    while let Some(&byte) = bytes.get(position) {
        let code = text.get(position + 1..position + 3);
        let code = code.filter(|_| byte == b'%');
        let code = code.filter(|code| code.bytes().all(|digit| digit.is_ascii_hexdigit()));
        let written = code.and_then(|code| u8::from_str_radix(code, 16).ok());
        if let Some(written) = written.filter(|written| *written != 0) {
            plain.push(written);
            position += 3;
        } else {
            plain.push(byte);
            position += 1;
        }
    }
    plain
}

/// Vero per `programma::indirizzo`. Un indirizzo IPv6 fra parentesi quadre ha altri caratteri, prima dei due punti.
fn names_a_program(text: &str) -> bool {
    let is_name = |name: &str| {
        let is_part = |character: char| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.' | '_')
        };
        name.chars().all(is_part)
    };
    text.split_once("::").is_some_and(|(name, _)| is_name(name))
}

impl TryFrom<String> for RemoteAddress {
    type Error = InvalidRemoteAddress;

    fn try_from(text: String) -> Result<Self, InvalidRemoteAddress> {
        Self::parse(&text).ok_or(InvalidRemoteAddress)
    }
}

impl fmt::Debug for RemoteAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RemoteAddress(…)")
    }
}
