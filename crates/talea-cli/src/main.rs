//! Comando `talea`: avvia il servizio web locale e ne gestisce accessi e certificato.
//!
//! I commenti sulle opzioni sono in inglese perché diventano il testo di `--help`.

mod commands;
mod error;

use std::error::Error;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use talea_app::ask_for_git;
use talea_core::product;

use crate::commands::{cert, open, serve};
use crate::error::CliError;

#[derive(Debug, Parser)]
#[command(name = product::COMMAND, version, about = "Talea, a lightweight Git client")]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start the local web service
    Serve(serve::ServeArguments),
    /// Open the running service in the browser with a new one-time sign-in link
    Open(open::OpenArguments),
    /// Manage the certificate of the local web service
    #[command(subcommand)]
    Cert(cert::CertCommand),
}

fn main() -> ExitCode {
    if let Some(code) = ask_for_git() {
        return code;
    }
    match run(Arguments::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&error);
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<(), CliError> {
    match command {
        Command::Serve(arguments) => serve::run(arguments),
        Command::Open(arguments) => open::run(&arguments),
        Command::Cert(command) => cert::run(&command),
    }
}

/// Mostra l'errore e, sotto, le cause che lo hanno prodotto.
fn report(error: &CliError) {
    eprintln!("error: {error}");
    let mut cause = error.source();
    while let Some(error) = cause {
        eprintln!("  caused by: {error}");
        cause = error.source();
    }
}
