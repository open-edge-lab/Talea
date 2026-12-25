//! Avvia il `git` installato e trasforma il suo output in tipi di dominio.

mod discover;
mod error;
mod filters;
mod history;
mod locate;
mod process;
mod references;
mod runner;
mod status;
mod version;

pub use discover::discover_repository;
pub use error::GitError;
pub use history::read_history;
pub use locate::{GitInstallation, SearchEnvironment};
pub use references::read_references;
pub use runner::Git;
pub use status::read_status;
pub use version::GitVersion;
