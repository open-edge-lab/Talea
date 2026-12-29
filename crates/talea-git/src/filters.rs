//! Filtri, cioè programmi che git avvia per confrontare il contenuto dei file.
//!
//! Aprire una cartella ricevuta da altri non deve eseguire nulla, quindi in lettura si disattivano
//! tutti. Anche quelli installati dall'utente: Git LFS, per esempio, avvia a sua volta le
//! "estensioni" indicate nella configurazione del repository.

use std::collections::BTreeSet;

use talea_core::{Program, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::runner::{ConfigOverride, Git};
use crate::settings::{filter_name, read_settings};

/// Impostazioni da aggiungere a un comando perché non avvii alcun filtro.
pub(crate) async fn disable_filters(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ConfigOverride>, GitError> {
    let settings = read_settings(git, repository).await?;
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
    let filters = origins.filter_map(filter_name).collect();
    let filtered = read_filtered_by(git, repository, &filters, paths).await?;
    Ok(!filtered.is_empty())
}

/// Fra i file indicati, quelli che passano da un filtro installato su questo computer.
pub async fn read_filtered(
    git: &Git,
    repository: &RepositoryLayout,
    paths: &[RepositoryPath],
) -> Result<BTreeSet<String>, GitError> {
    if paths.is_empty() {
        return Ok(BTreeSet::new());
    }
    let settings = read_settings(git, repository).await?;
    let names = settings.iter().map(|setting| setting.key.as_str());
    let filters = names.filter_map(filter_name).collect();
    read_filtered_by(git, repository, &filters, paths).await
}

pub async fn read_filtered_by(
    git: &Git,
    repository: &RepositoryLayout,
    filters: &BTreeSet<&str>,
    paths: &[RepositoryPath],
) -> Result<BTreeSet<String>, GitError> {
    if filters.is_empty() || paths.is_empty() {
        return Ok(BTreeSet::new());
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
    let files = files.iter();
    let filtered = files.filter(|[_, _, value]| filters.contains(value));
    Ok(filtered.map(|[path, ..]| (*path).to_owned()).collect())
}

fn disabled(filter: &str) -> impl Iterator<Item = ConfigOverride> {
    let programs = ["clean", "smudge", "process"].map(|key| (key, ""));
    // Un filtro obbligatorio e vuoto farebbe fallire il comando.
    let settings = programs.into_iter().chain([("required", "false")]);
    settings.map(move |(key, value)| ConfigOverride {
        key: format!("filter.{filter}.{key}"),
        value: value.into(),
    })
}
