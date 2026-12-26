//! Hook di un repository: dove si trovano, quali sono e con che contenuto.

use std::io::ErrorKind;
use std::path::Path;

use talea_core::{Program, ProgramKind, RepositoryLayout, RepositoryPath};

use super::places::SourcePlace;
use crate::error::GitError;
use crate::hashing::{Purpose, hash_files};
use crate::runner::Git;
use crate::settings::Setting;
use crate::work_file::is_link;

const FOLDER: &str = "core.hookspath";

/// Hook che git può trovare.
#[derive(Debug, Default)]
pub struct Hooks {
    /// Quelli scelti dal repository.
    pub list: Vec<Program>,
    /// Da dove vengono, per la parte che i file di lavoro possono cambiare.
    pub places: Vec<SourcePlace>,
    /// Vero se stanno in una cartella scelta dall'utente, fuori dal repository. Quali siano lo sa lui.
    pub is_own_folder: bool,
}

pub async fn read_hooks(
    git: &Git,
    repository: &RepositoryLayout,
    settings: &[Setting],
) -> Result<Hooks, GitError> {
    let chosen = settings
        .iter()
        .rfind(|setting| setting.key == FOLDER && !setting.value.is_empty());
    let folder = match chosen {
        None => repository.common_dir().join("hooks"),
        Some(setting) => {
            if let Some(inside) = RepositoryPath::parse(setting.value.as_str()) {
                // Un percorso che parte da qui porta fra i file del repository, chiunque l'abbia scelto.
                repository.root().join(inside.as_str())
            } else if setting.is_from_repository || is_relative(&setting.value) {
                // Fuori dal repository può essere ovunque, anche su un altro computer: non si va a cercare,
                // e resta visibile l'impostazione.
                let shown = program("core.hookspath", setting.value.clone(), None);
                let is_listed = setting.is_from_repository;
                let shown = (!is_listed).then_some(shown).into_iter().collect();
                return Ok(Hooks {
                    list: shown,
                    places: vec![SourcePlace::Unknown],
                    is_own_folder: false,
                });
            } else {
                // Quelli di una cartella scelta dall'utente sono i suoi.
                return Ok(Hooks {
                    is_own_folder: true,
                    ..Hooks::default()
                });
            }
        }
    };
    let shown = folder.strip_prefix(repository.root()).unwrap_or(&folder);
    let shown = shown.to_string_lossy().replace('\\', "/");
    // Anche la cartella fra i dati di git può essere un collegamento che porta fra i file di lavoro, e lo
    // stesso vale per ogni hook che contiene.
    let mut places: Vec<_> = SourcePlace::of(repository, &folder).into_iter().collect();
    let Some(names) = list(&folder).await else {
        // C'è, ma non dice che cosa contiene. Git gli hook li chiama per nome, senza elencarli.
        return Ok(Hooks {
            list: vec![program("hooks", shown, None)],
            places,
            is_own_folder: false,
        });
    };
    let files = names.iter().map(|name| folder.join(name));
    let linked = files.filter(|file| is_link(file));
    places.extend(linked.filter_map(|file| SourcePlace::of(repository, &file)));
    let present = names.iter().filter(|name| folder.join(name).is_file());
    let present: Vec<_> = present.collect();
    let paths = present.iter().map(|name| folder.join(name));
    let paths: Vec<_> = paths
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    let versions = hash_files(git, repository, &paths, Purpose::Recognise).await?;
    let version_of = |name: &String| {
        let position = present.iter().position(|known| *known == name)?;
        versions.get(position).map(ToString::to_string)
    };
    let hooks = names.iter().map(|name| {
        let origin = format!("hooks/{name}");
        program(&origin, format!("{shown}/{name}"), version_of(name))
    });
    Ok(Hooks {
        list: hooks.collect(),
        places,
        is_own_folder: false,
    })
}

fn program(origin: &str, command: String, version: Option<String>) -> Program {
    Program {
        kind: ProgramKind::Program,
        origin: origin.to_owned(),
        command,
        version,
        is_from_repository: true,
    }
}

/// Vero per un percorso che git fa partire dalla cartella di lavoro. Quelli con `~` partono da quella
/// dell'utente, e quelli con `%` da quella di git.
fn is_relative(path: &str) -> bool {
    let has_drive = path.as_bytes().get(1) == Some(&b':');
    !path.starts_with(['/', '\\', '~', '%']) && !has_drive
}

/// Nomi degli hook, in ordine. Niente se la cartella c'è ma non si riesce a guardarci dentro.
async fn list(folder: &Path) -> Option<Vec<String>> {
    let mut entries = match tokio::fs::read_dir(folder).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            // Un collegamento può portare a una cartella che un altro commit ha.
            return folder.symlink_metadata().is_err().then(Vec::new);
        }
        Err(_) => return None,
    };
    let mut names = Vec::new();
    while let Some(entry) = entries.next_entry().await.ok()? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_hook(&name) && is_runnable(&entry.path()).await {
            names.push(name);
        }
    }
    names.sort();
    Some(names)
}

/// Git conosce gli hook per nome, e l'elenco cresce: meglio mostrare un file di troppo che tacerne uno.
/// Quelli di esempio non partono mai.
fn is_hook(name: &str) -> bool {
    let is_example = Path::new(name)
        .extension()
        .is_some_and(|extension| extension == "sample");
    !is_example && !name.starts_with('.')
}

/// Git avvia solo i file eseguibili, dove il sistema li distingue. Un collegamento che non porta a nulla può
/// trovare qualcosa più tardi.
async fn is_runnable(file: &Path) -> bool {
    let Ok(kind) = tokio::fs::metadata(file).await else {
        return true;
    };
    #[cfg(unix)]
    let is_executable = std::os::unix::fs::PermissionsExt::mode(&kind.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let is_executable = true;
    kind.is_file() && is_executable
}
