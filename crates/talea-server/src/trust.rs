//! Certificati attendibili per l'utente corrente.
//!
//! Tutto passa dagli strumenti del sistema e riguarda solo l'utente che li avvia: non servono
//! diritti di amministratore. Windows e macOS chiedono una conferma con una propria finestra.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use thiserror::Error;

use crate::certificate::{CertificateError, LocalCertificate};

#[derive(Debug, Error)]
pub enum TrustError {
    #[error(transparent)]
    Certificate(#[from] CertificateError),
    #[error("{} could not be started", tool.display())]
    MissingTool { tool: PathBuf, source: io::Error },
    #[error("{} refused the request: {message}", tool.display())]
    Refused { tool: PathBuf, message: String },
}

/// Archivio dei certificati attendibili dell'utente.
#[derive(Debug)]
pub struct TrustStore<'a> {
    /// Cartella privata in cui preparare i file da consegnare agli strumenti del sistema.
    folder: &'a Path,
}

impl<'a> TrustStore<'a> {
    pub fn new(folder: &'a Path) -> Self {
        Self { folder }
    }

    pub fn is_trusted(&self, certificate: &LocalCertificate) -> Result<bool, TrustError> {
        platform::is_trusted(self.folder, certificate)
    }

    /// Rende attendibile il certificato, al posto di eventuali versioni precedenti.
    pub fn trust(&self, certificate: &LocalCertificate) -> Result<(), TrustError> {
        if self.is_trusted(certificate)? {
            return Ok(());
        }
        platform::trust(&certificate.export_public(self.folder)?)
    }

    /// Toglie il certificato dall'archivio; non fa nulla se non c'è.
    pub fn remove(&self, certificate: &LocalCertificate) -> Result<(), TrustError> {
        if self.is_trusted(certificate)? {
            platform::remove(&certificate.export_public(self.folder)?, certificate)
        } else {
            Ok(())
        }
    }
}

/// Avvia uno strumento e ne restituisce l'esito, qualunque sia.
fn attempt<A: AsRef<OsStr>>(
    tool: &Path,
    arguments: impl IntoIterator<Item = A>,
) -> Result<Output, TrustError> {
    Command::new(tool)
        .args(arguments)
        .output()
        .map_err(|source| TrustError::MissingTool {
            tool: tool.to_owned(),
            source,
        })
}

/// Avvia uno strumento che deve riuscire.
fn run<A: AsRef<OsStr>>(
    tool: &Path,
    arguments: impl IntoIterator<Item = A>,
) -> Result<(), TrustError> {
    let output = attempt(tool, arguments)?;
    if output.status.success() {
        return Ok(());
    }
    let text = if output.stderr.is_empty() {
        &output.stdout
    } else {
        &output.stderr
    };
    let message = String::from_utf8_lossy(text).trim().to_owned();
    Err(TrustError::Refused {
        tool: tool.to_owned(),
        message,
    })
}

#[cfg(windows)]
mod platform {
    use super::{LocalCertificate, OsString, Path, PathBuf, TrustError, attempt, run};

    /// Autorità attendibili dell'utente: qui le cercano Edge, Chrome e gli altri programmi.
    const STORE: &str = "Root";

    pub fn is_trusted(_: &Path, certificate: &LocalCertificate) -> Result<bool, TrustError> {
        let arguments = ["-user", "-store", STORE, certificate.serial_number()];
        Ok(attempt(&certutil(), arguments)?.status.success())
    }

    pub fn trust(file: &Path) -> Result<(), TrustError> {
        let options = ["-user", "-addstore", STORE].map(OsString::from);
        run(&certutil(), options.into_iter().chain([file.into()]))
    }

    pub fn remove(_: &Path, certificate: &LocalCertificate) -> Result<(), TrustError> {
        run(
            &certutil(),
            ["-user", "-delstore", STORE, certificate.serial_number()],
        )
    }

    /// Dalla cartella di sistema: Git e altri programmi hanno un `certutil` diverso nel PATH.
    fn certutil() -> PathBuf {
        let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        PathBuf::from(windows).join("System32").join("certutil.exe")
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{LocalCertificate, OsString, Path, TrustError, attempt, run};
    use crate::certificate::COMMON_NAME;

    const SECURITY: &str = "/usr/bin/security";

    pub fn is_trusted(folder: &Path, certificate: &LocalCertificate) -> Result<bool, TrustError> {
        let file = certificate.export_public(folder)?;
        let options = ["verify-cert", "-p", "ssl", "-c"].map(OsString::from);
        let output = attempt(
            Path::new(SECURITY),
            options.into_iter().chain([file.into()]),
        )?;
        Ok(output.status.success())
    }

    pub fn trust(file: &Path) -> Result<(), TrustError> {
        let options = ["add-trusted-cert", "-p", "basic", "-p", "ssl"].map(OsString::from);
        run(
            Path::new(SECURITY),
            options.into_iter().chain([file.into()]),
        )
    }

    pub fn remove(file: &Path, _: &LocalCertificate) -> Result<(), TrustError> {
        let options = [OsString::from("remove-trusted-cert"), file.into()];
        run(Path::new(SECURITY), options)?;
        run(
            Path::new(SECURITY),
            ["delete-certificate", "-c", COMMON_NAME],
        )
    }
}

/// Su Linux i browser usano un archivio proprio, gestito da `certutil` di NSS.
#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::{LocalCertificate, OsString, Path, PathBuf, TrustError, attempt, run};
    use crate::certificate::COMMON_NAME;

    const CERTUTIL: &str = "certutil";

    pub fn is_trusted(folder: &Path, certificate: &LocalCertificate) -> Result<bool, TrustError> {
        let expected = std::fs::read(certificate.export_public(folder)?).unwrap_or_default();
        for database in databases() {
            let output = attempt(
                Path::new(CERTUTIL),
                arguments(&database, &["-L", "-a", "-n", COMMON_NAME]),
            )?;
            if !output.status.success() || normalize(&output.stdout) != normalize(&expected) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn trust(file: &Path) -> Result<(), TrustError> {
        for database in databases() {
            // Una versione precedente ha lo stesso nome: se c'è va tolta, se manca non importa.
            attempt(
                Path::new(CERTUTIL),
                arguments(&database, &["-D", "-n", COMMON_NAME]),
            )?;
            // Firefox considera solo le autorità, Chrome e simili anche il singolo certificato.
            let trust = if is_firefox(&database) { "C,," } else { "P,," };
            let mut add = arguments(&database, &["-A", "-t", trust, "-n", COMMON_NAME, "-i"]);
            add.push(file.into());
            run(Path::new(CERTUTIL), add)?;
        }
        Ok(())
    }

    pub fn remove(_: &Path, _: &LocalCertificate) -> Result<(), TrustError> {
        for database in databases() {
            run(
                Path::new(CERTUTIL),
                arguments(&database, &["-D", "-n", COMMON_NAME]),
            )?;
        }
        Ok(())
    }

    /// Archivio di Chrome e simili, più quello di ogni profilo di Firefox.
    fn databases() -> Vec<PathBuf> {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let profiles = std::fs::read_dir(home.join(".mozilla/firefox"))
            .into_iter()
            .flatten();
        let firefox = profiles
            .flatten()
            .map(|profile| profile.path())
            .filter(|profile| profile.join("cert9.db").is_file());
        let shared = home.join(".pki/nssdb");
        shared
            .is_dir()
            .then_some(shared)
            .into_iter()
            .chain(firefox)
            .collect()
    }

    fn is_firefox(database: &Path) -> bool {
        database
            .components()
            .any(|part| part.as_os_str() == ".mozilla")
    }

    fn arguments(database: &Path, options: &[&str]) -> Vec<OsString> {
        let mut location = OsString::from("sql:");
        location.push(database);
        [OsString::from("-d"), location]
            .into_iter()
            .chain(options.iter().map(OsString::from))
            .collect()
    }

    /// Confronta due PEM senza badare agli a capo.
    fn normalize(pem: &[u8]) -> Vec<u8> {
        pem.iter()
            .copied()
            .filter(|byte| !byte.is_ascii_whitespace())
            .collect()
    }
}
