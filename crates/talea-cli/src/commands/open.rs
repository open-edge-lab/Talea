//! `talea open`

use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, SystemTime};

use clap::Args;
use talea_core::product;
use talea_server::LoginCodes;

use super::app_folders;
use crate::error::CliError;

const CONNECTION_PATIENCE: Duration = Duration::from_secs(1);

#[derive(Debug, Args)]
pub struct OpenArguments {
    /// Port of the running service
    #[arg(long, default_value_t = product::DEFAULT_PORT)]
    port: u16,
    /// Print the link instead of opening the browser; it works once and expires in two minutes
    #[arg(long)]
    print: bool,
}

pub fn run(arguments: &OpenArguments) -> Result<(), CliError> {
    let port = arguments.port;
    if !is_listening(port) {
        return Err(CliError::NotRunning { port });
    }
    let login_codes = LoginCodes::in_folder(app_folders()?.login_codes());
    if arguments.print {
        println!("{}", new_link(&login_codes, port)?);
        Ok(())
    } else {
        in_browser(&login_codes, port)
    }
}

/// Apre il browser predefinito con un nuovo link di accesso.
pub fn in_browser(login_codes: &LoginCodes, port: u16) -> Result<(), CliError> {
    open::that_detached(new_link(login_codes, port)?).map_err(CliError::Browser)
}

fn new_link(login_codes: &LoginCodes, port: u16) -> Result<String, CliError> {
    login_codes
        .issue_link(port, SystemTime::now())
        .map_err(CliError::SignInLink)
}

fn is_listening(port: u16) -> bool {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&address, CONNECTION_PATIENCE).is_ok()
}
