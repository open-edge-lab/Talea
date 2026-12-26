//! Filtri, cioè programmi che git avvia per confrontare il contenuto dei file.
//!
//! Aprire una cartella ricevuta da altri non deve eseguire nulla, quindi in lettura si disattivano
//! tutti. Anche quelli installati dall'utente: Git LFS, per esempio, avvia a sua volta le
//! "estensioni" indicate nella configurazione del repository.

use std::collections::BTreeSet;

use talea_core::{Program, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::program_settings::{filter_name, read_program_settings};
use crate::runner::{ConfigOverride, Git};

/// Impostazioni da aggiungere a un comando perché non avvii alcun filtro.
pub(crate) async fn disable_filters(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ConfigOverride>, GitError> {
    let settings = read_program_settings(git, repository).await?;
    let names = settings.iter().map(|setting| setting.key.as_str());
    let names: BTreeSet<_> = names.filter_map(filter_name).collect();
    Ok(names.into_iter().flat_map(disabled).collect())
}

/// Vero se uno dei file passa da un filtro. Senza, può sembrare modificato anche se non lo è.
pub async fn uses_filters(
    git: &Git,
    repository: &RepositoryLayout,
    programs: &[Program],
    paths: &[RepositoryPath],
) -> Result<bool, GitError> {
    let origins = programs.iter().map(|program| program.origin.as_str());
    let filters: BTreeSet<_> = origins.filter_map(filter_name).collect();
    if filters.is_empty() || paths.is_empty() {
        return Ok(false);
    }
    let paths: Vec<_> = paths.iter().map(RepositoryPath::as_str).collect();
    let output = git
        .reading(repository, "check-attr", ["-z", "--stdin", "filter"])
        .about(paths.join("\0").into_bytes())
        .output()
        .await?;
    // Per ogni file: percorso, nome dell'attributo, valore.
    let output = String::from_utf8_lossy(&output);
    let fields: Vec<_> = output.split_terminator('\0').collect();
    let (files, _) = fields.as_chunks::<3>();
    Ok(files.iter().any(|[_, _, value]| filters.contains(value)))
}

fn disabled(filter: &str) -> impl Iterator<Item = ConfigOverride> {
    let programs = ["clean", "smudge", "process"].map(|key| (key, ""));
    // Un filtro obbligatorio e vuoto farebbe fallire il comando.
    let settings = programs.into_iter().chain([("required", "false")]);
    settings.map(move |(key, value)| ConfigOverride {
        key: format!("filter.{filter}.{key}"),
        value,
    })
}
