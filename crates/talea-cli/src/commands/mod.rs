//! Un file per ogni sottocomando.

pub mod cert;
pub mod open;
pub mod serve;

use talea_app::AppFolders;
use talea_core::product;

use crate::error::CliError;

/// Cartelle dei dati, spostabili con una variabile d'ambiente.
fn app_folders() -> Result<AppFolders, CliError> {
    Ok(AppFolders::prepare(std::env::var_os(
        product::HOME_VARIABLE,
    ))?)
}
