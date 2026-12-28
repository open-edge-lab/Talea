//! Indirizzi in cui si trova un repository.

use std::fmt;

use schemars::JsonSchema;
use serde::Deserialize;
use thiserror::Error;

use crate::network_question::SecretText;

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
        let Some(end) = end_of_account(rest) else {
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

/// Dove finisce l'account in ciò che segue `://`, cioè la posizione della sua chiocciola. Niente se non c'è.
///
/// Una password incollata così com'è può contenere una barra, e allora il server sembrerebbe finire lì.
pub fn end_of_account(rest: &str) -> Option<usize> {
    let server = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if let Some(end) = server.rfind('@') {
        return Some(end);
    }
    let (_, port) = server.split_once(':')?;
    let is_port = port.bytes().all(|byte| byte.is_ascii_digit());
    if is_port || server.starts_with('[') {
        return None;
    }
    let mut ends = rest.match_indices('@').map(|(end, _)| end);
    ends.find(|end| starts_with_a_server(&rest[end + 1..]))
}

fn starts_with_a_server(text: &str) -> bool {
    let name = text.split('/').next().unwrap_or(text);
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || ".-:[]".contains(letter);
    !name.is_empty() && name.chars().all(is_part)
}

/// Cartella di questo PC a cui porta un indirizzo. Niente se per arrivarci ci si collega a un server. La regola è
/// quella di git, e il percorso può essere relativo alla cartella di lavoro.
pub fn local_folder_in(address: &str) -> Option<String> {
    if let Some((protocol, rest)) = address.split_once("://") {
        if protocol != "file" {
            return None;
        }
        let path = decoded(rest);
        // `file:///C:/app` e `file://C:/app` portano allo stesso posto, `file://server/app` su un altro computer.
        let without_slash = path.strip_prefix('/').filter(|path| has_drive(path));
        return Some(match without_slash {
            Some(path) => path.to_owned(),
            None if path.starts_with('/') || has_drive(&path) => path,
            None => format!("//{path}"),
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
    let bytes = text.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut position = 0;
    while let Some(&byte) = bytes.get(position) {
        let code = text.get(position + 1..position + 3);
        let code = code.filter(|_| byte == b'%');
        if let Some(written) = code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            plain.push(written);
            position += 3;
        } else {
            plain.push(byte);
            position += 1;
        }
    }
    String::from_utf8_lossy(&plain).into_owned()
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

#[cfg(test)]
mod tests {
    use super::{RemoteAddress, WrittenAccount, local_folder_in};
    use crate::SecretText;

    #[test]
    fn an_address_is_never_an_option_or_a_program() {
        for address in [
            "https://github.com/team/app.git",
            "git@github.com:team/app.git",
            "ssh://git@[::1]:2222/app.git",
            "[::1]:app.git",
            "file:///srv/app.git",
            r"C:\Projects\app.git",
            "../app",
            " https://example.com/a.git\t",
        ] {
            let parsed = RemoteAddress::parse(address);
            assert_eq!(parsed.unwrap().as_str(), address.trim());
        }
        for address in [
            "",
            "  ",
            "-upload-pack=touch marker",
            " --exec=x",
            "ext::sh -c touch% marker",
            "fd::7",
            "::x",
            "git-remote-x::y",
            "https://example.com/a\nurl = b",
        ] {
            assert!(RemoteAddress::parse(address).is_none(), "{address}");
        }
    }

    #[test]
    fn a_password_is_never_written() {
        let address = RemoteAddress::parse("https://me:secret@example.com").unwrap();
        assert!(!format!("{address:?}").contains("secret"));
    }

    #[test]
    fn a_password_in_an_address_is_kept_apart() {
        let account = |host: &str, user: &str, password: &str| {
            Some(WrittenAccount {
                protocol: "https".to_owned(),
                host: host.to_owned(),
                user: user.to_owned(),
                password: SecretText::new(password),
            })
        };
        for (written, left, expected) in [
            (
                "https://me:se%40cret%3a@example.com:8443/a.git",
                "https://me@example.com:8443/a.git",
                account("example.com:8443", "me", "se@cret:"),
            ),
            (
                "https://me:se/cret@example.com/@team/a.git",
                "https://me@example.com/@team/a.git",
                account("example.com", "me", "se/cret"),
            ),
            (
                "https://:token@example.com/a.git",
                "https://example.com/a.git",
                None,
            ),
            (
                "ssh://git:x@example.com/a.git",
                "ssh://git@example.com/a.git",
                None,
            ),
            (
                "https://token@example.com/a",
                "https://token@example.com/a",
                None,
            ),
            (
                "https://example.com:80/a@b",
                "https://example.com:80/a@b",
                None,
            ),
            ("https://[::1]:80/a@b.c", "https://[::1]:80/a@b.c", None),
            ("git@example.com:a:b@c", "git@example.com:a:b@c", None),
            ("../a:b@c", "../a:b@c", None),
        ] {
            let (address, account) = RemoteAddress::parse(written).unwrap().without_password();
            assert_eq!(address.as_str(), left);
            assert_eq!(account, expected, "{written}");
        }
    }

    #[test]
    fn a_folder_of_this_computer_is_told_from_a_server() {
        for (address, folder) in [
            ("/srv/app.git", Some("/srv/app.git")),
            ("../app", Some("../app")),
            ("./a:b", Some("./a:b")),
            ("app", Some("app")),
            ("file:///srv/my%20app", Some("/srv/my app")),
            ("file://server/app", Some("//server/app")),
            ("//server/app", Some("//server/app")),
            ("https://example.com/a", None),
            ("ssh://localhost/srv/app", None),
            ("me@example.com:srv/app", None),
            ("example:app", None),
            ("[::1]:app", None),
        ] {
            assert_eq!(local_folder_in(address).as_deref(), folder, "{address}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_drive_is_not_a_server() {
        for (address, folder) in [
            (r"C:\app", r"C:\app"),
            ("c:/app", "c:/app"),
            ("file:///C:/app", "C:/app"),
            ("file://C:/app", "C:/app"),
            (r"\\server\app", r"\\server\app"),
        ] {
            assert_eq!(local_folder_in(address).as_deref(), Some(folder));
        }
    }
}
