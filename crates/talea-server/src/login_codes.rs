//! Codici monouso con cui il browser ottiene l'accesso.
//!
//! `talea open` e il servizio sono processi diversi: si scambiano i codici attraverso la cartella
//! privata dell'utente, dove ogni codice è un file con l'impronta come nome e la scadenza come
//! contenuto. Chi può scrivere lì può già leggere la chiave del certificato.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::secret::{Fingerprint, Secret};

const VALIDITY: Duration = Duration::from_secs(120);

#[derive(Debug, Clone)]
pub struct LoginCodes {
    folder: PathBuf,
}

impl LoginCodes {
    pub fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Crea un codice e restituisce il link che lo contiene.
    ///
    /// Il codice sta nel frammento: il browser non lo invia al server, quindi non finisce nei log
    /// né nell'intestazione `Referer`.
    pub fn issue_link(&self, port: u16, now: SystemTime) -> io::Result<String> {
        self.remove_expired(now)?;
        let code = Secret::generate().map_err(io::Error::other)?;
        let expiry = seconds(now + VALIDITY).to_string();
        fs::write(self.file_of(&code.fingerprint()), expiry)?;
        Ok(format!("https://localhost:{port}/#code={}", code.reveal()))
    }

    /// Consuma un codice; vero solo la prima volta ed entro la scadenza.
    pub fn redeem(&self, code: &str, now: SystemTime) -> io::Result<bool> {
        let file = self.file_of(&Fingerprint::of(code));
        let Some(expiry) = read_expiry(&file)? else {
            return Ok(false);
        };
        // La cancellazione riesce a uno solo: è lei a decidere chi ha usato il codice.
        match fs::remove_file(&file) {
            Ok(()) => Ok(seconds(now) < expiry),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn remove_expired(&self, now: SystemTime) -> io::Result<()> {
        for entry in fs::read_dir(&self.folder)? {
            let file = entry?.path();
            if read_expiry(&file)?.is_some_and(|expiry| seconds(now) >= expiry) {
                remove_if_present(&file)?;
            }
        }
        Ok(())
    }

    fn file_of(&self, fingerprint: &Fingerprint) -> PathBuf {
        self.folder.join(fingerprint.as_str())
    }
}

/// `None` se il codice non esiste. Un contenuto illeggibile conta come già scaduto.
fn read_expiry(file: &Path) -> io::Result<Option<u64>> {
    match fs::read_to_string(file) {
        Ok(content) => Ok(Some(content.trim().parse().unwrap_or(0))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn remove_if_present(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn seconds(time: SystemTime) -> u64 {
    // Prima del 1970 ogni codice risulta valido solo rispetto ad altri orari altrettanto errati.
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use tempfile::TempDir;

    use super::LoginCodes;

    fn codes() -> (TempDir, LoginCodes) {
        let folder = tempfile::tempdir().unwrap();
        let codes = LoginCodes::in_folder(folder.path().to_owned());
        (folder, codes)
    }

    fn code_of(link: &str) -> &str {
        link.split_once("#code=").unwrap().1
    }

    #[test]
    fn code_works_only_once() {
        let (_folder, codes) = codes();
        let now = SystemTime::now();
        let link = codes.issue_link(7420, now).unwrap();

        assert!(link.starts_with("https://localhost:7420/#code="));
        assert!(codes.redeem(code_of(&link), now).unwrap());
        assert!(!codes.redeem(code_of(&link), now).unwrap());
    }

    #[test]
    fn code_expires() {
        let (folder, codes) = codes();
        let now = SystemTime::now();
        let link = codes.issue_link(7420, now).unwrap();
        let later = now + Duration::from_secs(121);

        assert!(!codes.redeem(code_of(&link), later).unwrap());

        codes.issue_link(7420, now).unwrap();
        codes.issue_link(7420, later).unwrap();
        assert_eq!(
            folder.path().read_dir().unwrap().count(),
            1,
            "expired codes must be removed"
        );
    }

    #[test]
    fn invented_codes_are_refused() {
        let (folder, codes) = codes();
        std::fs::write(folder.path().join("notes"), "9999999999").unwrap();
        for code in ["", "wrong", "notes", "../notes"] {
            assert!(!codes.redeem(code, SystemTime::now()).unwrap(), "{code:?}");
        }
    }

    #[test]
    fn code_itself_is_not_written_to_disk() {
        let (folder, codes) = codes();
        let link = codes.issue_link(7420, SystemTime::now()).unwrap();
        let entry = folder.path().read_dir().unwrap().next().unwrap().unwrap();

        assert_ne!(entry.file_name().to_str().unwrap(), code_of(&link));
        assert!(
            !std::fs::read_to_string(entry.path())
                .unwrap()
                .contains(code_of(&link))
        );
    }
}
