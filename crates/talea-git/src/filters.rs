//! Filtri definiti dal repository, cioè programmi che git avvia per confrontare i file.
//!
//! Aprire una cartella ricevuta da altri non deve eseguire nulla. In lettura si disattivano quindi
//! i filtri scritti nella configurazione del repository; quelli scelti dall'utente nella propria,
//! come Git LFS, restano attivi.

use std::collections::BTreeSet;
use std::path::Path;

use crate::error::GitError;
use crate::runner::{ConfigOverride, Git};

const COMMAND: &str = "config";

/// Impostazioni di un filtro che indicano un programma.
const PROGRAM_KEYS: [&str; 3] = ["clean", "smudge", "process"];

/// Impostazioni da aggiungere a un comando perché non avvii i filtri del repository.
pub(crate) async fn disable_repository_filters(
    git: &Git,
    directory: &Path,
) -> Result<Vec<ConfigOverride>, GitError> {
    let arguments = ["--list", "--show-scope", "--name-only", "-z"];
    let output = git.read(directory, COMMAND, arguments).await?;
    // Un nome illeggibile non si potrebbe disattivare: meglio rifiutare la lettura.
    let output = String::from_utf8(output).map_err(|_| GitError::InvalidOutput {
        command: COMMAND,
        reason: "the configuration is not valid UTF-8".to_owned(),
    })?;
    Ok(filters_of_repository(&output)
        .into_iter()
        .flat_map(disabled)
        .collect())
}

/// Nomi dei filtri definiti dal repository, letti da coppie `<ambito>\0<chiave>\0`.
fn filters_of_repository(output: &str) -> BTreeSet<&str> {
    let entries: Vec<&str> = output.split_terminator('\0').collect();
    let (pairs, _) = entries.as_chunks::<2>();
    pairs
        .iter()
        .filter(|[scope, _]| matches!(*scope, "local" | "worktree"))
        .filter_map(|[_, key]| {
            let (name, key) = key.strip_prefix("filter.")?.rsplit_once('.')?;
            PROGRAM_KEYS.contains(&key).then_some(name)
        })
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
    use super::filters_of_repository;

    #[test]
    fn only_programs_chosen_by_the_repository_are_listed() {
        let output = "system\0filter.lfs.clean\0\
                      global\0filter.lfs.process\0\
                      local\0core.bare\0\
                      local\0filter.crypt.clean\0\
                      local\0filter.crypt.smudge\0\
                      local\0filter.harmless.required\0\
                      worktree\0filter.with.dots=and equals.process\0";

        let filters: Vec<_> = filters_of_repository(output).into_iter().collect();

        assert_eq!(filters, ["crypt", "with.dots=and equals"]);
    }
}
