//! Indirizzo di un server che ospita dei progetti.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Più lungo non è un indirizzo che qualcuno scriva.
const LONGEST: usize = 255;

/// Indirizzo da cui comincia un servizio, come `https://gitlab.com` o `https://example.com/gitlab`. Non finisce mai con
/// una barra, e non contiene account.
///
/// È sempre `https`: ci passa un token. Fa eccezione questo stesso computer, da cui non esce nulla.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub struct ServerAddress(String);

#[derive(Debug, Error)]
#[error("this is not the https address of a server")]
pub struct InvalidServerAddress;

impl ServerAddress {
    /// Accetta anche il solo nome del server, come lo si scrive di solito.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_end_matches('/');
        if text.len() > LONGEST {
            return None;
        }
        let (protocol, rest) = text.split_once("://").unwrap_or(("https", text));
        let protocol = protocol.to_ascii_lowercase();
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let (name, port) = host.rsplit_once(':').unwrap_or((host, ""));
        let name = name.to_ascii_lowercase();
        let is_here = ["localhost", "127.0.0.1"].contains(&name.as_str());
        let is_private = protocol == "https" || (protocol == "http" && is_here);
        let has_port = host.contains(':');
        let is_port = port.parse::<u16>().is_ok_and(|port| port > 0);
        let is_folder = |part: &str| is_plain(part) && !part.starts_with('.');
        let is_valid = is_private
            && is_name(&name)
            && (is_port || !has_port)
            && (path.is_empty() || path.split('/').all(is_folder));
        if !is_valid {
            return None;
        }
        let usual = if protocol == "https" { "443" } else { "80" };
        let port = Some(port).filter(|port| has_port && *port != usual);
        let port = port.map_or_else(String::new, |port| format!(":{port}"));
        let path = Some(path).filter(|path| !path.is_empty());
        let path = path.map_or_else(String::new, |path| format!("/{path}"));
        Some(Self(format!("{protocol}://{name}{port}{path}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// `https`, oppure `http` per questo computer.
    pub fn protocol(&self) -> &str {
        self.parts().0
    }

    /// Nome del server ed eventuale porta, come `example.com:8443`.
    pub fn host(&self) -> &str {
        self.parts().1
    }

    /// Nome del server, senza la porta.
    pub fn name(&self) -> &str {
        let host = self.host();
        host.split_once(':').map_or(host, |(name, _)| name)
    }

    /// Vero se il servizio è solo in una cartella: lo stesso server può ospitare anche le pagine di altri.
    pub fn shares_its_host(&self) -> bool {
        !self.path().is_empty()
    }

    /// Cartella del server da cui comincia il servizio: di solito è vuota, altrimenti è come `gitlab`.
    pub fn path(&self) -> &str {
        self.parts().2
    }

    fn parts(&self) -> (&str, &str, &str) {
        let (protocol, rest) = self.0.split_once("://").unwrap_or(("https", &self.0));
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        (protocol, host, path)
    }
}

/// Solo lettere del nostro alfabeto: in altri ce ne sono di uguali, e un nome sembrerebbe quello di un altro server.
/// Chi ne ha uno così lo scrive come `xn--…`.
fn is_name(name: &str) -> bool {
    let is_label = |label: &str| {
        let is_letter = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        !label.is_empty() && !label.starts_with('-') && label.bytes().all(is_letter)
    };
    name.split('.').all(is_label)
}

fn is_plain(text: &str) -> bool {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"._~-".contains(&byte);
    !text.is_empty() && text.bytes().all(is_plain)
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl TryFrom<String> for ServerAddress {
    type Error = InvalidServerAddress;

    fn try_from(text: String) -> Result<Self, InvalidServerAddress> {
        Self::parse(&text).ok_or(InvalidServerAddress)
    }
}

impl From<ServerAddress> for String {
    fn from(address: ServerAddress) -> Self {
        address.0
    }
}

#[cfg(test)]
mod tests {
    use super::ServerAddress;

    #[test]
    fn an_address_has_one_form_only() {
        for (written, expected) in [
            ("gitlab.com", "https://gitlab.com"),
            (" https://GitLab.com/ ", "https://gitlab.com"),
            ("https://example.com:443", "https://example.com"),
            ("HTTPS://example.com:8443/", "https://example.com:8443"),
            ("https://example.com/gitlab//", "https://example.com/gitlab"),
            ("http://localhost:3000", "http://localhost:3000"),
            ("http://127.0.0.1:80", "http://127.0.0.1"),
        ] {
            let address = ServerAddress::parse(written).unwrap();
            assert_eq!(address.as_str(), expected, "{written}");
            assert_eq!(ServerAddress::parse(expected), Some(address));
        }
        let address = ServerAddress::parse("https://example.com:8443/tools/gitlab").unwrap();
        let parts = (address.protocol(), address.host(), address.name());
        assert_eq!(parts, ("https", "example.com:8443", "example.com"));
        assert_eq!(address.path(), "tools/gitlab");
    }

    #[test]
    fn a_token_never_goes_where_others_could_read_it() {
        for refused in [
            "",
            "https://",
            "http://example.com",
            "http://127.0.0.1.example.com",
            "http://localhost.example.com",
            "ftp://example.com",
            "https://me@example.com",
            "https://me:secret@example.com",
            "https://github.com@evil.example",
            "https://example.com?x=1",
            "https://example.com#x",
            "https://example.com/../x",
            "https://example.com/a b",
            "https://example.com:0",
            "https://example.com:",
            "https://example.com:70000",
            "https://example.com:80:80",
            "https://-example.com",
            "https://example..com",
            // Una «а» cirillica.
            "https://gitl\u{430}b.com",
            "https://example.com\\@github.com",
            "https://example.com\r\nHost: github.com",
        ] {
            assert_eq!(ServerAddress::parse(refused), None, "{refused:?}");
        }
        let long = format!("https://{}.com", "a".repeat(300));
        assert_eq!(ServerAddress::parse(&long), None);
    }
}
