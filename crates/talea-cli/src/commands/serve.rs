//! `talea serve`

use std::path::{Path, PathBuf};

use clap::Args;
use talea_app::{
    App, AppFolders, AppParts, FolderAccess, Settings, home_folder, start_logging,
    stop_starting_programs,
};
use talea_core::product;
use talea_server::{LocalCertificate, LoginCodes, Service, TrustStore};
use time::OffsetDateTime;

use super::{app_folders, open};
use crate::error::CliError;

/// Il servizio passa quasi tutto il tempo ad aspettare git: pochi thread bastano e pesano meno.
const WORKER_THREADS: usize = 2;

#[derive(Debug, Args)]
pub struct ServeArguments {
    /// Port of the local service
    #[arg(long, default_value_t = product::DEFAULT_PORT)]
    port: u16,
    /// Folder in which repositories may be opened; repeat it for more than one
    /// [default: home folder and current folder]
    #[arg(long = "root", value_name = "FOLDER")]
    roots: Vec<PathBuf>,
    /// Do not open the browser
    #[arg(long)]
    no_open: bool,
}

pub fn run(arguments: ServeArguments) -> Result<(), CliError> {
    let folders = app_folders()?;
    let _logs = start_logging(&folders.logs(), "service")?;
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(WORKER_THREADS)
        .enable_all()
        .build()
        .map_err(CliError::Runtime)?
        .block_on(serve(arguments, &folders))
}

async fn serve(arguments: ServeArguments, folders: &AppFolders) -> Result<(), CliError> {
    let roots = if arguments.roots.is_empty() {
        default_roots()
    } else {
        arguments.roots
    };
    let access = FolderAccess::within(roots).await.map_err(CliError::Root)?;
    let settings = Settings::in_folder(folders.settings());
    let parts = AppParts::of_this_computer(access, settings).asking_for_git();
    let app = App::new(parts.keeping_pictures_in(folders.pictures()));
    let certificate =
        LocalCertificate::load_or_create(&folders.certificate(), OffsetDateTime::now_utc())?;
    let login_codes = LoginCodes::in_folder(folders.login_codes());

    let service = Service::bind(app, &certificate, login_codes.clone(), arguments.port)?;
    let port = service.port();
    println!("{} is listening on https://localhost:{port}", product::NAME);
    suggest_trust(&folders.certificate(), &certificate);
    if arguments.no_open {
        println!("Run `talea open` to sign in from the browser.");
    } else {
        open::in_browser(&login_codes, port)?;
    }
    println!("Press Ctrl+C to stop.");
    let stopped = service.run(stop_requested()).await;
    stop_starting_programs();
    Ok(stopped?)
}

fn default_roots() -> Vec<PathBuf> {
    // Senza cartella corrente resta quella personale, e viceversa: l'elenco vuoto non ammette
    // nulla, che è il comportamento prudente.
    home_folder()
        .into_iter()
        .chain(std::env::current_dir().ok())
        .collect()
}

/// Un certificato non ancora attendibile non impedisce l'avvio: il browser mostra un avviso.
fn suggest_trust(folder: &Path, certificate: &LocalCertificate) {
    match TrustStore::new(folder).is_trusted(certificate) {
        Ok(true) => {}
        Ok(false) => println!("The browser will show a warning until you run `talea cert trust`."),
        Err(error) => tracing::warn!(%error, "the trusted certificates could not be read"),
    }
}

/// Si completa quando l'utente o il sistema chiedono di fermare il servizio.
async fn stop_requested() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }
            return;
        }
    }
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "Ctrl+C cannot be received; stopping");
    }
}
