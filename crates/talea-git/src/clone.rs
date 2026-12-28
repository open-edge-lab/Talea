//! I passi di un clone, uno alla volta.
//!
//! `git clone` li farebbe da solo, ma finché non ha finito non c'è un repository in cui seguirlo, rispondere alle sue
//! domande e fermarlo.

mod first_files;
mod remote_head;

use std::path::Path;

use talea_core::{ReferenceName, RepositoryLayout};

pub use self::first_files::{start_from, wait_for_first_commit, write_first_files};
pub use self::remote_head::{RemoteHead, read_remote_head, read_waiting_branch};
use crate::error::GitError;
use crate::runner::Git;
use crate::settings::read_settings;

/// Con che cosa un repository identifica i suoi oggetti. Due con formati diversi non si possono scambiare nulla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectFormat {
    Sha1,
    Sha256,
}

/// Prepara un repository vuoto in una cartella vuota, con ciò che l'utente vuole trovare in quelli nuovi.
pub async fn create_repository(
    git: &Git,
    folder: &Path,
    format: ObjectFormat,
) -> Result<(), GitError> {
    // Va sempre detto: quello che git sceglie da sé dipende dalla versione.
    let format = match format {
        ObjectFormat::Sha1 => "--object-format=sha1",
        ObjectFormat::Sha256 => "--object-format=sha256",
    };
    git.create(folder, "init", ["--quiet", format]).await
}

/// Come si chiama il remoto da cui si clona: `origin`, se l'utente non ha scelto un altro nome per tutti.
pub async fn read_name_for_remote(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<ReferenceName, GitError> {
    let settings = read_settings(git, repository).await?;
    let named = settings
        .iter()
        .rfind(|setting| setting.key == "clone.defaultremotename");
    let named = named.map_or("origin", |setting| setting.value.as_str());
    ReferenceName::parse(named).ok_or_else(|| GitError::RemoteUnknown {
        name: named.to_owned(),
    })
}
