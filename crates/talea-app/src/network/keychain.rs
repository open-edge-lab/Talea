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
    /// Dove git si rivolge solo a Talea, perché c'è un account collegato: di quale server si tratta, fra quelli che gli
    /// si sono indicati.
    pub alone_at: Option<usize>,
}

impl Step {
    /// Git può aggiungerne altri, e chi non li conosce li ignora.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "get" => Some(Self::Get),
            "store" => Some(Self::Store),
            "erase" => Some(Self::Erase),
            _ => None,
        }
    }
}

impl KeychainRequest {
    pub fn read(step: Step, alone_at: Option<usize>, input: impl BufRead) -> Option<Self> {
        let mut request = Self {
            step,
            protocol: String::new(),
            host: String::new(),
            path: None,
            user: None,
            alone_at,
        };
        for line in input.split(b'\n') {
            let line = line.ok()?;
            if line.is_empty() {
                break;
            }
            let separator = line.iter().position(|byte| *byte == b'=')?;
            // Alcune righe riportano ciò che ha scritto il server, con qualsiasi alfabeto: qui non servono.
            let place = match &line[..separator] {
                b"protocol" => &mut request.protocol,
                b"host" => &mut request.host,
                b"path" => request.path.insert(String::new()),
                b"username" => request.user.insert(String::new()),
                _ => continue,
            };
            *place = String::from_utf8(line[separator + 1..].to_vec()).ok()?;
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
            password=secret\nwwwauth[]=Basic realm=\"D\xe9p\xf4t\"\n\nhost=ignored\n";
        let request = KeychainRequest::read(Step::Store, Some(1), &written[..]).unwrap();
        assert_eq!(request.alone_at, Some(1));
        assert_eq!(request.step, Step::Store);
        assert_eq!(request.user.as_deref(), Some("però=giulia"));
        assert_eq!(request.place().unwrap().server(), "a.b:8443");
        assert!(!format!("{request:?}").contains("secret"));
    }

    #[test]
    fn what_is_not_a_request_is_ignored() {
        assert_eq!(Step::named("capability"), None);
        for written in [&b"no separator\n\n"[..], &b"host=\xff\n\n"[..]] {
            assert_eq!(KeychainRequest::read(Step::Get, None, written), None);
        }
        let without_host = KeychainRequest::read(Step::Get, None, &b"protocol=https\n\n"[..]);
        assert_eq!(without_host.unwrap().place(), None);
        // Il server vero è il secondo: un nome così non deve far credere che sia il primo.
        let written = b"protocol=https\nhost=evil.example\nusername=github.com/x\n\n";
        let deceptive = KeychainRequest::read(Step::Get, None, &written[..]).unwrap();
        assert_eq!(deceptive.place().unwrap().server(), "evil.example");
    }
}
