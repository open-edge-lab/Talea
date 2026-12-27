//! Come git parla con un portachiavi: righe `nome=valore`, fino a una vuota.
//!
//! Talea si presenta come uno di loro. Così protocollo, server e nome arrivano separati: in una frase da leggere, come
//! `Password for 'https://…'`, un indirizzo scritto apposta potrebbe farsi passare per un altro.

use std::io::BufRead;

use serde::{Deserialize, Serialize};
use talea_git::AccountPlace;

use super::accounts::Account;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Gli serve un account.
    Get,
    /// Quello che ha usato va bene.
    Store,
    /// Il server lo ha rifiutato.
    Erase,
}

/// Richiesta di git. La password, che accompagna gli ultimi due passi, qui non serve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeychainRequest {
    pub step: Step,
    protocol: String,
    host: String,
    path: Option<String>,
    pub user: Option<String>,
}

impl KeychainRequest {
    pub fn read(step: &str, input: impl BufRead) -> Option<Self> {
        let step = match step {
            "get" => Step::Get,
            "store" => Step::Store,
            "erase" => Step::Erase,
            // Git può aggiungerne altri, e chi non li conosce li ignora.
            _ => return None,
        };
        let mut request = Self {
            step,
            protocol: String::new(),
            host: String::new(),
            path: None,
            user: None,
        };
        for line in input.split(b'\n') {
            let line = line.ok()?;
            if line.is_empty() {
                break;
            }
            let line = String::from_utf8(line).ok()?;
            match line.split_once('=')? {
                ("protocol", value) => value.clone_into(&mut request.protocol),
                ("host", value) => value.clone_into(&mut request.host),
                ("path", value) => request.path = Some(value.to_owned()),
                ("username", value) => request.user = Some(value.to_owned()),
                _ => {}
            }
        }
        Some(request)
    }

    pub fn place(&self) -> Option<AccountPlace> {
        AccountPlace::new(&self.protocol, &self.host, self.path.as_deref())
    }
}

/// Righe con cui rispondere a chi vuole un account.
pub fn describe(account: &Account) -> [String; 2] {
    let Account { user, password } = account;
    [
        format!("username={user}"),
        format!("password={}", password.reveal()),
    ]
}

#[cfg(test)]
mod tests {
    use super::{KeychainRequest, Step};

    #[test]
    fn a_request_is_read_without_its_password() {
        let written =
            b"capability[]=authtype\nprotocol=https\nhost=a.b:8443\nusername=per\xc3\xb2=giulia\n\
            password=secret\nwwwauth[]=Basic realm=\"x\"\n\nhost=ignored\n";
        let request = KeychainRequest::read("store", &written[..]).unwrap();
        assert_eq!(request.step, Step::Store);
        assert_eq!(request.user.as_deref(), Some("però=giulia"));
        assert_eq!(request.place().unwrap().server(), "a.b:8443");
        assert!(!format!("{request:?}").contains("secret"));
    }

    #[test]
    fn what_is_not_a_request_is_ignored() {
        for (step, written) in [
            ("get", &b"no separator\n\n"[..]),
            ("get", &b"host=\xff\n\n"[..]),
            ("capability", &b"protocol=https\nhost=a.b\n\n"[..]),
        ] {
            assert_eq!(KeychainRequest::read(step, written), None);
        }
        let without_host = KeychainRequest::read("get", &b"protocol=https\n\n"[..]);
        assert_eq!(without_host.unwrap().place(), None);
        // Il server vero è il secondo: un nome così non deve far credere che sia il primo.
        let written = b"protocol=https\nhost=evil.example\nusername=github.com/x\n\n";
        let deceptive = KeychainRequest::read("get", &written[..]).unwrap();
        assert_eq!(deceptive.place().unwrap().server(), "evil.example");
    }
}
