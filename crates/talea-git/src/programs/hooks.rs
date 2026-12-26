//! Hook di un repository: dove si trovano, quali sono e con che contenuto.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use talea_core::{Program, ProgramKind, RepositoryLayout, RepositoryPath};

use crate::commit::COMPARE;
use crate::error::GitError;
use crate::hashing::{Purpose, hash_files};
use crate::overwriting::Arrival;
use crate::runner::Git;
use crate::settings::Setting;

const FOLDER: &str = "core.hookspath";

/// Dove il repository tiene i suoi hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HooksPlace {
    /// Fra i dati di git, o in una cartella dell'utente: cambiare commit non li tocca.
    Fixed,
    /// Fra i file di lavoro: ogni commit può averne di diversi.
    WorkTree(RepositoryPath),
    /// Non si riesce a saperlo.
    Unknown,
}

pub async fn read_hooks(
    git: &Git,
    repository: &RepositoryLayout,
    settings: &[Setting],
) -> Result<(Vec<Program>, HooksPlace), GitError> {
    let chosen = settings
        .iter()
        .rfind(|setting| setting.key == FOLDER && !setting.value.is_empty());
    let (folder, inside) = match chosen {
        None => (repository.common_dir().join("hooks"), None),
        Some(setting) => {
            if let Some(inside) = RepositoryPath::parse(setting.value.as_str()) {
                // Un percorso che parte da qui porta fra i file del repository, chiunque l'abbia scelto.
                (repository.root().join(inside.as_str()), Some(inside))
            } else if setting.is_from_repository || is_relative(&setting.value) {
                // Fuori dal repository può essere ovunque, anche su un altro computer: non si va a cercare,
                // e resta visibile l'impostazione.
                let shown = program("core.hookspath", setting.value.clone(), None);
                let is_listed = setting.is_from_repository;
                let shown = (!is_listed).then_some(shown).into_iter().collect();
                return Ok((shown, HooksPlace::Unknown));
            } else {
                // Quelli di una cartella scelta dall'utente sono i suoi.
                return Ok((Vec::new(), HooksPlace::Fixed));
            }
        }
    };
    let shown = folder.strip_prefix(repository.root()).unwrap_or(&folder);
    let shown = shown.to_string_lossy().replace('\\', "/");
    let place = place_of(repository, &folder, inside);
    let Some(names) = list(&folder).await else {
        // C'è, ma non dice che cosa contiene. Git gli hook li chiama per nome, senza elencarli.
        return Ok((vec![program("hooks", shown, None)], place));
    };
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
    Ok((hooks.collect(), place))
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

/// Anche la cartella fra i dati di git può essere un collegamento, che porta fra i file di lavoro. `inside` è
/// dove dice di trovarsi, se è fra quelli.
fn place_of(
    repository: &RepositoryLayout,
    folder: &Path,
    inside: Option<RepositoryPath>,
) -> HooksPlace {
    let real = |path: &Path| std::fs::canonicalize(path);
    let folder = match real(folder) {
        Ok(folder) => folder,
        Err(_) if folder.symlink_metadata().is_ok() => return HooksPlace::Unknown,
        // Manca, ma un altro commit può averla.
        Err(_) => return inside.map_or(HooksPlace::Fixed, HooksPlace::WorkTree),
    };
    let inside = |of: &Path| -> Option<PathBuf> {
        let of = real(of).unwrap_or_else(|_| of.to_owned());
        folder.strip_prefix(of).ok().map(Path::to_owned)
    };
    if inside(repository.git_dir()).is_some() || inside(repository.common_dir()).is_some() {
        return HooksPlace::Fixed;
    }
    let Some(inside) = inside(repository.root()) else {
        // Chi l'ha messa altrove l'ha indicata con un collegamento, che si vede fra i programmi.
        return HooksPlace::Fixed;
    };
    let inside = inside.to_string_lossy().replace('\\', "/");
    RepositoryPath::parse(inside).map_or(HooksPlace::Unknown, HooksPlace::WorkTree)
}

impl HooksPlace {
    /// Vero se dei file in arrivo cambiano gli hook, o potrebbero.
    pub async fn is_changed_by(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        arrivals: &[Arrival],
    ) -> Result<bool, GitError> {
        let folder = match self {
            Self::Fixed => return Ok(false),
            Self::Unknown => return Ok(true),
            Self::WorkTree(folder) => folder.as_str(),
        };
        for arrival in arrivals {
            let changes = match arrival {
                Arrival::Replay { onto, tip } => {
                    let range = format!("{onto}..{tip}");
                    let arguments = ["--max-count=1", &range, "--", folder];
                    git.reading(repository, "rev-list", arguments)
                }
                Arrival::Whole { commit } | Arrival::Change { to: commit, .. } => {
                    let arguments = ["--name-only", "HEAD", commit, "--", folder];
                    git.reading(repository, COMPARE, arguments)
                }
                Arrival::Merge { commit } => {
                    let commit = commit.to_string();
                    let arguments = ["--name-only", "HEAD", &commit, "--", folder];
                    git.reading(repository, COMPARE, arguments)
                }
            };
            if !changes.output().await?.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
