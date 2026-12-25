//! `talea cert`

use clap::Subcommand;
use talea_server::{LocalCertificate, TrustStore};
use time::OffsetDateTime;

use super::app_folders;
use crate::error::CliError;

#[derive(Debug, Subcommand)]
pub enum CertCommand {
    /// Make the browsers of this user accept the certificate
    Trust,
    /// Undo `trust`
    Remove,
    /// Tell whether the certificate is trusted
    Status,
}

pub fn run(command: &CertCommand) -> Result<(), CliError> {
    let folder = app_folders()?.certificate();
    let certificate = LocalCertificate::load_or_create(&folder, OffsetDateTime::now_utc())?;
    let store = TrustStore::new(&folder);
    match command {
        CertCommand::Trust => {
            println!(
                "The system may ask you to confirm. The certificate is only valid for localhost."
            );
            store.trust(&certificate)?;
            println!(
                "The certificate is trusted. Restart the browser if it still shows a warning."
            );
        }
        CertCommand::Remove => {
            store.remove(&certificate)?;
            println!("The certificate is no longer trusted.");
        }
        CertCommand::Status => {
            let state = if store.is_trusted(&certificate)? {
                "trusted"
            } else {
                "not trusted"
            };
            println!("The certificate is {state}.");
        }
    }
    Ok(())
}
