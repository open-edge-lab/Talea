//! Tutti i programmi che git può avviare lavorando su un repository: hook, filtri, firme.

use std::collections::BTreeMap;
use std::path::Path;

use talea_core::{Program, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::program_settings::{ProgramSetting, read_program_settings};
use crate::runner::Git;

const HOOKS_FOLDER: &str = "core.hookspath";

/// Programmi che possono partire, prima quelli scelti dal repository.
pub async fn read_programs(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<Program>, GitError> {
    let settings = read_program_settings(git, repository).await?;
    let hooks = read_hooks(repository, &settings).await;
    let (own, others): (Vec<_>, Vec<_>) = settings
        .into_iter()
        .partition(|setting| setting.is_from_repository);
    // Le impostazioni dell'utente cedono a quelle del repository con lo stesso nome, e fra loro vale
    // l'ultima. Di quelle del repository si mostrano tutti i valori: potrebbe averne nascosto uno.
    let mut inherited: BTreeMap<_, _> = others
        .into_iter()
        .map(|setting| (setting.key.clone(), setting))
        .collect();
    inherited.retain(|key, _| own.iter().all(|setting| setting.key != *key));
    let programs = own
        .into_iter()
        .map(from_setting)
        .chain(hooks)
        .chain(inherited.into_values().map(from_setting));
    // Un valore vuoto spegne il programma.
    Ok(programs
        .filter(|program| !program.command.is_empty())
        .collect())
}

fn from_setting(setting: ProgramSetting) -> Program {
    Program {
        origin: setting.key,
        command: setting.value,
        is_from_repository: setting.is_from_repository,
    }
}

/// Hook che si trovano fra i dati di git o nella cartella scelta dal repository. Quelli di una cartella
/// scelta dall'utente sono i suoi.
async fn read_hooks(repository: &RepositoryLayout, settings: &[ProgramSetting]) -> Vec<Program> {
    let chosen = settings
        .iter()
        .rfind(|setting| setting.key == HOOKS_FOLDER && !setting.value.is_empty());
    let folder = match chosen {
        None => repository.common_dir().join("hooks"),
        Some(setting) if setting.is_from_repository => {
            // Fuori dal repository può essere ovunque, anche su un altro computer: non si va a
            // cercare, e resta visibile l'impostazione.
            let Some(inside) = RepositoryPath::parse(setting.value.as_str()) else {
                return Vec::new();
            };
            repository.root().join(inside.as_str())
        }
        Some(_) => return Vec::new(),
    };
    let mut names = Vec::new();
    // Se manca non ci sono hook.
    if let Ok(mut entries) = tokio::fs::read_dir(&folder).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_hook(&name) && is_runnable(&entry.path()).await {
                names.push(name);
            }
        }
    }
    names.sort();
    let shown = folder.strip_prefix(repository.root()).unwrap_or(&folder);
    let shown = shown.to_string_lossy().replace('\\', "/");
    names
        .into_iter()
        .map(|name| Program {
            command: format!("{shown}/{name}"),
            origin: format!("hooks/{name}"),
            is_from_repository: true,
        })
        .collect()
}

/// Git conosce gli hook per nome, e l'elenco cresce: meglio mostrare un file di troppo che tacerne uno.
/// Quelli di esempio non partono mai.
fn is_hook(name: &str) -> bool {
    let is_example = Path::new(name)
        .extension()
        .is_some_and(|extension| extension == "sample");
    !is_example && !name.starts_with('.')
}

/// Git avvia solo i file eseguibili, dove il sistema li distingue.
async fn is_runnable(file: &Path) -> bool {
    let Ok(kind) = tokio::fs::metadata(file).await else {
        return false;
    };
    #[cfg(unix)]
    let is_executable = std::os::unix::fs::PermissionsExt::mode(&kind.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let is_executable = true;
    kind.is_file() && is_executable
}
