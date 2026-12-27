//! Che cosa chiede ssh, ricavato dal testo che mostrerebbe in un terminale.
//!
//! Il testo può averlo scritto il server a cui ci si collega. Per questo non apre mai un account che Talea conosce, e una
//! richiesta di password si mostra com'è scritta.

use talea_core::QuestionAbout;

pub fn question_in(text: &str) -> QuestionAbout {
    let text = text.trim();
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

#[cfg(test)]
mod tests {
    use talea_core::QuestionAbout;

    use super::question_in;

    #[test]
    fn questions_are_recognized() {
        let text = |text: &str| text.to_owned();
        for (asked, question) in [
            (
                "Enter passphrase for key '/home/giulia/.ssh/id_ed25519': ",
                QuestionAbout::Passphrase {
                    key: text("/home/giulia/.ssh/id_ed25519"),
                },
            ),
            (
                "The authenticity of host 'example.com (203.0.113.7)' can't be established.\nED25519 key fingerprint is SHA256:abc/def+1.\nThis key is not known by any other names.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ",
                QuestionAbout::UnknownServer {
                    server: text("example.com (203.0.113.7)"),
                    fingerprint: text("SHA256:abc/def+1"),
                },
            ),
            (
                "(giulia@example.com) Verification code: ",
                QuestionAbout::Other {
                    text: text("(giulia@example.com) Verification code:"),
                },
            ),
            (
                "Password for 'https://giulia@github.com': ",
                QuestionAbout::Other {
                    text: text("Password for 'https://giulia@github.com':"),
                },
            ),
        ] {
            assert_eq!(question_in(asked), question, "{asked}");
        }
    }
}
