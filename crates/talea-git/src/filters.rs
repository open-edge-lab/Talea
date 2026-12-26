//! Filtri, cioè programmi che git avvia per confrontare il contenuto dei file.
//!
//! Aprire una cartella ricevuta da altri non deve eseguire nulla, quindi in lettura si disattivano
//! tutti. Anche quelli installati dall'utente: Git LFS, per esempio, avvia a sua volta le
//! "estensioni" indicate nella configurazione del repository.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{FilterCommand, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::runner::{ConfigOverride, Git};

const COMMAND: &str = "config";

const FILTER: &str = "filter.";

/// Impostazioni di un filtro che indicano un programma.
const PROGRAM_KEYS: [&str; 3] = ["clean", "smudge", "process"];

/// Impostazioni da aggiungere a un comando perché non avvii alcun filtro.
pub(crate) async fn disable_filters(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ConfigOverride>, GitError> {
    let settings = read_program_settings(git, repository).await?;
    let names: BTreeSet<_> = settings.iter().filter_map(Setting::filter).collect();
    Ok(names.into_iter().flat_map(disabled).collect())
}

/// Comandi che i filtri di un repository possono avviare, prima quelli scelti da lui.
pub async fn read_filter_commands(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<FilterCommand>, GitError> {
    let settings = read_program_settings(git, repository).await?;
    // Se un'impostazione è ripetuta vale l'ultima, quella più vicina al repository.
    let last: BTreeMap<_, _> = settings
        .into_iter()
        .map(|setting| (setting.key.clone(), setting))
        .collect();
    let mut commands: Vec<_> = last
        .into_values()
        .filter(|setting| !setting.value.is_empty())
        .map(|setting| FilterCommand {
            setting: setting.key,
            command: setting.value,
            is_from_repository: setting.is_from_repository,
        })
        .collect();
    commands.sort_by_key(|command| !command.is_from_repository);
    Ok(commands)
}

/// Vero se uno dei file passa da un filtro. Senza, può sembrare modificato anche se non lo è.
pub async fn uses_filters(
    git: &Git,
    repository: &RepositoryLayout,
    commands: &[FilterCommand],
    paths: &[RepositoryPath],
) -> Result<bool, GitError> {
    let filters = commands.iter().filter_map(|command| {
        let (name, _) = split_filter(&command.setting)?;
        Some(name)
    });
    let filters: BTreeSet<_> = filters.collect();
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

/// Impostazione che indica un programma.
#[derive(Debug, PartialEq, Eq)]
struct Setting {
    key: String,
    value: String,
    is_from_repository: bool,
}

impl Setting {
    /// Nome del filtro. Le estensioni di Git LFS non ne hanno uno: senza di lui non partono.
    fn filter(&self) -> Option<&str> {
        split_filter(&self.key).map(|(name, _)| name)
    }
}

async fn read_program_settings(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<Setting>, GitError> {
    let output = git
        .reading(repository, COMMAND, ["--list", "--show-scope", "-z"])
        .output()
        .await?;
    parse_program_settings(&output).ok_or_else(|| GitError::InvalidOutput {
        command: COMMAND,
        // Un nome illeggibile non si potrebbe disattivare: meglio rifiutare la lettura.
        reason: "a setting has a name that is not valid UTF-8".to_owned(),
    })
}

/// Per ogni impostazione git scrive da dove viene, uno zero, il nome, un a capo, il valore e uno zero.
fn parse_program_settings(output: &[u8]) -> Option<Vec<Setting>> {
    let mut fields = output.split(|byte| *byte == 0);
    let mut settings = Vec::new();
    while let (Some(scope), Some(entry)) = (fields.next(), fields.next()) {
        let mut parts = entry.splitn(2, |byte| *byte == b'\n');
        let name = parts.next()?;
        let Ok(key) = std::str::from_utf8(name) else {
            if name.starts_with(FILTER.as_bytes()) {
                return None;
            }
            continue;
        };
        if split_filter(key).is_some() || is_lfs_extension(key) {
            settings.push(Setting {
                key: key.to_owned(),
                value: String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned(),
                is_from_repository: matches!(scope, b"local" | b"worktree"),
            });
        }
    }
    Some(settings)
}

/// Divide `filter.<nome>.<impostazione>`, se è una di quelle che indicano un programma.
fn split_filter(key: &str) -> Option<(&str, &str)> {
    split_program(key.strip_prefix(FILTER)?)
}

fn is_lfs_extension(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    let extension = key.strip_prefix("lfs.extension.");
    extension.and_then(split_program).is_some()
}

fn split_program(setting: &str) -> Option<(&str, &str)> {
    let parts = setting.rsplit_once('.');
    parts.filter(|(_, key)| PROGRAM_KEYS.contains(key))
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
    use super::{Setting, parse_program_settings};

    #[test]
    fn only_settings_that_name_a_program_are_kept() {
        let output = b"system\0filter.lfs.clean\ngit-lfs clean -- %f\0global\0user.name\nZo\xeb\0\
            local\0core.bare\nfalse\0local\0filter.harmless.required\0\
            local\0filter.with.dots=and equals.smudge\nfirst\nsecond\0\
            worktree\0lfs.extension.evil.clean\nevil\0";

        let settings = parse_program_settings(output).unwrap();

        let expected = [
            ("filter.lfs.clean", "git-lfs clean -- %f", false),
            ("filter.with.dots=and equals.smudge", "first\nsecond", true),
            ("lfs.extension.evil.clean", "evil", true),
        ];
        let expected = expected.map(|(key, value, is_from_repository)| Setting {
            key: key.to_owned(),
            value: value.to_owned(),
            is_from_repository,
        });
        assert_eq!(settings, expected);
        let names: Vec<_> = settings.iter().filter_map(Setting::filter).collect();
        assert_eq!(names, ["lfs", "with.dots=and equals"]);
    }

    #[test]
    fn a_filter_whose_name_cannot_be_read_is_refused() {
        let hidden = parse_program_settings(b"local\0filter.\xff.clean\nevil\0");
        assert_eq!(hidden, None);
        let harmless = parse_program_settings(b"local\0branch.\xff.remote\norigin\0");
        assert_eq!(harmless, Some(Vec::new()));
    }
}
