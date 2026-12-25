//! Certificato con cui il servizio si presenta al browser.
//!
//! È generato sul PC, vale solo per `localhost` e non può firmarne altri. Chi ne rubasse la chiave
//! potrebbe fingersi un servizio locale di questo PC, non un sito qualunque: è la differenza con
//! un'autorità di certificazione locale, la cui chiave aprirebbe tutto il traffico.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use data_encoding::HEXLOWER;
use rcgen::{
    CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    KeyUsagePurpose, SerialNumber,
};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use thiserror::Error;
use time::{Duration, OffsetDateTime};

/// Nome mostrato dal sistema fra i certificati attendibili.
pub(crate) const COMMON_NAME: &str = "Talea localhost";

const STORED_FILE: &str = "localhost.json";
const PUBLIC_FILE: &str = "localhost.crt";
const NAMES: [&str; 3] = ["localhost", "127.0.0.1", "::1"];
const VALIDITY: Duration = Duration::days(365);

/// Si rinnova poco prima della scadenza: ogni rinnovo richiede una nuova conferma dell'utente.
const RENEW_BEFORE: Duration = Duration::days(7);

/// Margine per gli orologi leggermente indietro.
const CLOCK_TOLERANCE: Duration = Duration::hours(1);

#[derive(Debug, Error)]
pub enum CertificateError {
    #[error("{} could not be read or written", file.display())]
    Storage { file: PathBuf, source: io::Error },
    #[error("the certificate could not be created")]
    Generation(#[from] rcgen::Error),
    #[error("no random numbers are available")]
    Randomness(#[from] getrandom::Error),
    #[error("the certificate cannot be used")]
    Unusable(#[from] rustls::Error),
    #[error("the certificate is not readable")]
    Unreadable(#[from] rustls::pki_types::pem::Error),
}

/// Certificato e chiave, salvati insieme in un solo file perché non possano mai scompagnarsi.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalCertificate {
    certificate: String,
    private_key: String,
    serial_number: String,
    expires_at: i64,
}

impl std::fmt::Debug for LocalCertificate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LocalCertificate")
            .field("serial_number", &self.serial_number)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

impl LocalCertificate {
    /// Usa il certificato salvato, se è ancora buono; altrimenti ne crea uno nuovo.
    pub fn load_or_create(folder: &Path, now: OffsetDateTime) -> Result<Self, CertificateError> {
        let file = folder.join(STORED_FILE);
        if let Some(stored) = read_stored(&file)?
            && now.unix_timestamp() < stored.expires_at - RENEW_BEFORE.whole_seconds()
        {
            return Ok(stored);
        }
        let created = Self::create(now)?;
        write_private(&file, &created)
            .map_err(|source| CertificateError::Storage { file, source })?;
        tracing::info!(serial_number = created.serial_number, "certificate created");
        Ok(created)
    }

    fn create(now: OffsetDateTime) -> Result<Self, CertificateError> {
        let mut serial_number = [0; 16];
        getrandom::fill(&mut serial_number)?;
        // Il primo bit a zero lo rende un numero positivo, come chiede il formato.
        serial_number[0] &= 0x7f;

        let mut params = CertificateParams::new(NAMES.map(str::to_owned))?;
        params.distinguished_name = DistinguishedName::new();
        params
            .distinguished_name
            .push(DnType::CommonName, COMMON_NAME);
        params.is_ca = IsCa::ExplicitNoCa;
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.serial_number = Some(SerialNumber::from_slice(&serial_number));
        params.not_before = now - CLOCK_TOLERANCE;
        params.not_after = now + VALIDITY;

        let key = KeyPair::generate()?;
        Ok(Self {
            certificate: params.self_signed(&key)?.pem(),
            private_key: key.serialize_pem(),
            serial_number: HEXLOWER.encode(&serial_number),
            expires_at: params.not_after.unix_timestamp(),
        })
    }

    pub(crate) fn serial_number(&self) -> &str {
        &self.serial_number
    }

    /// Scrive la sola parte pubblica, da consegnare agli strumenti del sistema.
    pub(crate) fn export_public(&self, folder: &Path) -> Result<PathBuf, CertificateError> {
        let file = folder.join(PUBLIC_FILE);
        match fs::write(&file, &self.certificate) {
            Ok(()) => Ok(file),
            Err(source) => Err(CertificateError::Storage { file, source }),
        }
    }

    pub(crate) fn tls_config(&self) -> Result<Arc<rustls::ServerConfig>, CertificateError> {
        let certificate = CertificateDer::from_pem_slice(self.certificate.as_bytes())?;
        let key = PrivateKeyDer::from_pem_slice(self.private_key.as_bytes())?;
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![certificate], key)?;
        config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        Ok(Arc::new(config))
    }
}

/// `None` se non c'è ancora o se il contenuto non è valido: in entrambi i casi se ne crea uno.
fn read_stored(file: &Path) -> Result<Option<LocalCertificate>, CertificateError> {
    let content = match fs::read(file) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(CertificateError::Storage {
                file: file.to_owned(),
                source,
            });
        }
    };
    Ok(serde_json::from_slice(&content)
        .inspect_err(|error| tracing::warn!(%error, "the stored certificate is not valid"))
        .ok())
}

/// Scrive un file intero o niente, leggibile solo dall'utente.
fn write_private(file: &Path, content: &LocalCertificate) -> io::Result<()> {
    let folder = file.parent().unwrap_or(Path::new("."));
    let mut temporary = NamedTempFile::new_in(folder)?;
    temporary.write_all(&serde_json::to_vec(content)?)?;
    temporary.as_file().sync_all()?;
    temporary.persist(file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use time::{Duration, OffsetDateTime};

    use super::{LocalCertificate, STORED_FILE};

    #[test]
    fn certificate_is_kept_until_it_is_about_to_expire() {
        let folder = tempfile::tempdir().unwrap();
        let now = OffsetDateTime::now_utc();
        let load = |now| LocalCertificate::load_or_create(folder.path(), now).unwrap();

        let first = load(now);
        assert_eq!(
            load(now + Duration::days(300)).serial_number,
            first.serial_number
        );

        let renewed = load(now + Duration::days(360));
        assert_ne!(renewed.serial_number, first.serial_number);
        assert_eq!(
            load(now + Duration::days(361)).serial_number,
            renewed.serial_number
        );
    }

    #[test]
    fn damaged_file_is_replaced() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(STORED_FILE), "{ half a fi").unwrap();
        let certificate =
            LocalCertificate::load_or_create(folder.path(), OffsetDateTime::now_utc()).unwrap();
        assert!(certificate.tls_config().is_ok());
    }

    #[test]
    fn private_key_stays_out_of_debug_and_exported_files() {
        let folder = tempfile::tempdir().unwrap();
        let certificate =
            LocalCertificate::load_or_create(folder.path(), OffsetDateTime::now_utc()).unwrap();
        let exported = certificate.export_public(folder.path()).unwrap();

        assert!(
            !std::fs::read_to_string(exported)
                .unwrap()
                .contains("PRIVATE KEY")
        );
        assert!(!format!("{certificate:?}").contains("PRIVATE KEY"));
    }
}
