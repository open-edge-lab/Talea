//! Indirizzi in cui si trova un repository.

use std::fmt;

use schemars::JsonSchema;
use serde::Deserialize;
use thiserror::Error;

/// Indirizzo di un repository, come `https://github.com/team/app.git`, `git@github.com:team/app.git` o una cartella.
///
/// Non può sembrare un'opzione, e non può essere un comando: git ne avvierebbe uno per `ext::sh -c …`. Può contenere una
/// password, quindi non si mostra e non finisce nei log.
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
}

/// Vero per `programma::indirizzo`. Un indirizzo IPv6 fra parentesi quadre ha altri caratteri, prima dei due punti.
fn names_a_program(text: &str) -> bool {
    let is_name = |name: &str| {
        let is_part = |character: char| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.' | '_')
        };
        !name.is_empty() && name.chars().all(is_part)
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
    use super::RemoteAddress;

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
}
