//! Che cosa chiedono git e ssh, ricavato dal testo che mostrerebbero in un terminale.

use talea_core::QuestionAbout;

/// Domanda di un programma, così come la scrive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    /// Prima git chiede il nome, poi la password: per l'utente è una domanda sola.
    User {
        place: Place,
    },
    Password {
        place: Place,
        user: String,
    },
    Other(QuestionAbout),
}

/// Dove vale un account: `https://example.com`, `ssh://example.com`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Place(String);

impl Place {
    /// Come lo riconosce l'utente.
    pub fn server(&self) -> &str {
        self.0
            .split_once("://")
            .map_or(&self.0, |(_, server)| server)
    }

    /// Indirizzo per il portachiavi di git, che di ssh non sa nulla.
    pub fn address(&self) -> Option<&str> {
        (!self.0.starts_with("ssh://")).then_some(&self.0)
    }
}

impl Prompt {
    pub fn read(text: &str) -> Self {
        let text = text.trim();
        let quoted = |start: &str| Some(text.strip_prefix(start)?.split_once('\'')?.0);
        if let Some(address) = quoted("Username for '") {
            let (place, _) = parts_of(address);
            return Self::User { place };
        }
        if let Some(address) = quoted("Password for '") {
            let (place, user) = parts_of(address);
            return Self::Password { place, user };
        }
        // `me@example.com's password:`
        if let Some((user, server)) = text
            .strip_suffix("'s password:")
            .and_then(|account| account.split_once('@'))
        {
            return Self::Password {
                place: Place(format!("ssh://{server}")),
                user: user.to_owned(),
            };
        }
        Self::Other(question_in(text))
    }
}

fn question_in(text: &str) -> QuestionAbout {
    if let Some(key) = text.strip_prefix("Enter passphrase for ") {
        let key = key.strip_prefix("key ").unwrap_or(key);
        let key = key.trim_end_matches(':').trim_matches('\'').to_owned();
        return QuestionAbout::Passphrase { key };
    }
    let unknown = text.split_once("authenticity of host '");
    if let Some((_, rest)) = unknown
        && text.contains("(yes/no")
        && let Some((server, _)) = rest.split_once('\'')
    {
        // `ED25519 key fingerprint is SHA256:…`, senza il punto finale.
        let words = rest.split_whitespace();
        let mut fingerprints = words.filter(|word| word.starts_with("SHA256:"));
        let fingerprint = fingerprints.next().unwrap_or_default();
        return QuestionAbout::UnknownServer {
            server: server.to_owned(),
            fingerprint: fingerprint.trim_end_matches('.').to_owned(),
        };
    }
    let text = text.to_owned();
    QuestionAbout::Other { text }
}

/// Server e utente di un indirizzo come `https://me@example.com:8443/team.git`.
fn parts_of(address: &str) -> (Place, String) {
    let (protocol, rest) = address.split_once("://").unwrap_or(("https", address));
    let account = rest.split('/').next().unwrap_or(rest);
    let (user, server) = account.rsplit_once('@').unwrap_or(("", account));
    (Place(format!("{protocol}://{server}")), user.to_owned())
}

#[cfg(test)]
mod tests {
    use talea_core::QuestionAbout;

    use super::{Place, Prompt};

    #[test]
    fn questions_are_recognized() {
        let text = |text: &str| text.to_owned();
        for (asked, prompt) in [
            (
                "Username for 'https://gitlab.example.com': ",
                Prompt::User {
                    place: Place(text("https://gitlab.example.com")),
                },
            ),
            (
                "Password for 'https://giulia@gitlab.example.com:8443/team.git': ",
                Prompt::Password {
                    place: Place(text("https://gitlab.example.com:8443")),
                    user: text("giulia"),
                },
            ),
            (
                "git@example.com's password: ",
                Prompt::Password {
                    place: Place(text("ssh://example.com")),
                    user: text("git"),
                },
            ),
            (
                "Enter passphrase for key '/home/giulia/.ssh/id_ed25519': ",
                Prompt::Other(QuestionAbout::Passphrase {
                    key: text("/home/giulia/.ssh/id_ed25519"),
                }),
            ),
            (
                "The authenticity of host 'example.com (203.0.113.7)' can't be established.\nED25519 key fingerprint is SHA256:abc/def+1.\nThis key is not known by any other names.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ",
                Prompt::Other(QuestionAbout::UnknownServer {
                    server: text("example.com (203.0.113.7)"),
                    fingerprint: text("SHA256:abc/def+1"),
                }),
            ),
            (
                "(giulia@example.com) Verification code: ",
                Prompt::Other(QuestionAbout::Other {
                    text: text("(giulia@example.com) Verification code:"),
                }),
            ),
        ] {
            assert_eq!(Prompt::read(asked), prompt, "{asked}");
        }
    }
}
