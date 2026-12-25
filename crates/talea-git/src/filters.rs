//! Filtri, cioè programmi che git avvia per confrontare il contenuto dei file.
//!
//! Aprire una cartella ricevuta da altri non deve eseguire nulla, quindi in lettura si disattivano
//! tutti. Anche quelli installati dall'utente: Git LFS, per esempio, avvia a sua volta le
//! "estensioni" indicate nella configurazione del repository.

use std::collections::BTreeSet;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::{ConfigOverride, Git};

const COMMAND: &str = "config";

/// Impostazioni di un filtro che indicano un programma.
const PROGRAM_KEYS: [&str; 3] = ["clean", "smudge", "process"];

/// Impostazioni da aggiungere a un comando perché non avvii alcun filtro.
pub(crate) async fn disable_filters(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ConfigOverride>, GitError> {
    let keys = read_configuration_keys(git, repository).await?;
    Ok(filter_names(&keys).into_iter().flat_map(disabled).collect())
}

/// Filtri da cui dipende il contenuto dei file indicati. Senza di loro un file può sembrare
/// modificato anche se non lo è.
pub async fn read_filters_of(
    git: &Git,
    repository: &RepositoryLayout,
    paths: &[String],
) -> Result<Vec<String>, GitError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let keys = read_configuration_keys(git, repository).await?;
    let known = filter_names(&keys);
    if known.is_empty() {
        return Ok(Vec::new());
    }
    let input = paths.join("\0").into_bytes();
    let arguments = ["-z", "--stdin", "filter"];
    let output = git
        .read_about(repository, "check-attr", &arguments, input)
        .await?;
    // Per ogni file: percorso, nome dell'attributo, valore.
    let output = String::from_utf8_lossy(&output);
    let fields: Vec<_> = output.split_terminator('\0').collect();
    let (files, _) = fields.as_chunks::<3>();
    let used: BTreeSet<_> = files
        .iter()
        .filter_map(|[_, _, value]| known.get(value))
        .collect();
    Ok(used.into_iter().map(|name| (*name).to_owned()).collect())
}

async fn read_configuration_keys(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<String, GitError> {
    let output = git
        .read(repository, COMMAND, ["--list", "--name-only", "-z"])
        .await?;
    // Un nome illeggibile non si potrebbe disattivare: meglio rifiutare la lettura.
    String::from_utf8(output).map_err(|_| GitError::InvalidOutput {
        command: COMMAND,
        reason: "the configuration is not valid UTF-8".to_owned(),
    })
}

/// Nomi dei filtri fra le chiavi di configurazione, separate da `\0`.
fn filter_names(keys: &str) -> BTreeSet<&str> {
    keys.split_terminator('\0')
        .filter_map(|key| key.strip_prefix("filter.")?.rsplit_once('.'))
        .filter(|(_, setting)| PROGRAM_KEYS.contains(setting))
        .map(|(name, _)| name)
        .collect()
}

fn disabled(filter: &str) -> impl Iterator<Item = ConfigOverride> {
    let programs = PROGRAM_KEYS.map(|key| (key, ""));
    // Un filtro obbligatorio e vuoto farebbe fallire il comando.
    let settings = programs.into_iter().chain([("required", "false")]);
    settings.map(move |(key, value)| ConfigOverride {
        key: format!("filter.{filter}.{key}"),
        value,
    })
}

#[cfg(test)]
mod tests {
    use super::filter_names;

    #[test]
    fn every_filter_with_a_program_is_listed_once() {
        let keys = "filter.lfs.clean\0filter.lfs.process\0core.bare\0filter.harmless.required\0\
                    filter.with.dots=and equals.smudge\0";

        let names: Vec<_> = filter_names(keys).into_iter().collect();

        assert_eq!(names, ["lfs", "with.dots=and equals"]);
    }
}
