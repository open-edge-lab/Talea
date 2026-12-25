//! Valori segreti casuali e loro impronte.

use std::fmt;

use data_encoding::{BASE64URL_NOPAD, HEXLOWER};
use sha2::{Digest, Sha256};

const SECRET_BYTES: usize = 32;

/// Segreto casuale da consegnare al browser. Non compare mai nei messaggi di debug.
pub struct Secret(String);

impl Secret {
    pub fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; SECRET_BYTES];
        getrandom::fill(&mut bytes)?;
        Ok(Self(BASE64URL_NOPAD.encode(&bytes)))
    }

    /// Mostra il segreto: solo per consegnarlo a chi l'ha chiesto.
    pub fn reveal(&self) -> &str {
        &self.0
    }

    pub fn fingerprint(&self) -> Fingerprint {
        Fingerprint::of(&self.0)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(***)")
    }
}

/// Impronta di un segreto.
///
/// Si conserva e si cerca questa: chi la legge non può risalire al segreto, e il tempo di una
/// ricerca non rivela nulla su quelli validi.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fingerprint(String);

impl Fingerprint {
    pub fn of(secret: &str) -> Self {
        Self(HEXLOWER.encode(&Sha256::digest(secret.as_bytes())))
    }

    /// Solo cifre esadecimali, quindi utilizzabile come nome di file.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{Fingerprint, Secret};

    #[test]
    fn secrets_are_different_and_never_printed() {
        let (first, second) = (Secret::generate().unwrap(), Secret::generate().unwrap());
        assert_ne!(first.reveal(), second.reveal());
        assert!(!format!("{first:?}").contains(first.reveal()));
    }

    #[test]
    fn fingerprint_is_a_safe_file_name() {
        let fingerprint = Fingerprint::of("../../escape");
        assert_eq!(fingerprint.as_str().len(), 64);
        assert!(
            fingerprint
                .as_str()
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        );
    }
}
