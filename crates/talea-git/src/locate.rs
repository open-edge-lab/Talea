//! Ricerca di git sul PC e preparazione dell'ambiente in cui avviarlo.

use std::borrow::Cow;
use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::GitError;
use crate::process::{self, Bond, Console, ProcessLimits, ProcessRequest};
use crate::version::GitVersion;

const EXECUTABLE: &str = if cfg!(windows) { "git.exe" } else { "git" };

const PROBE_LIMITS: ProcessLimits = ProcessLimits {
    // Appena acceso, un PC lento può metterci parecchio anche solo a leggere l'eseguibile.
    time: Duration::from_secs(30),
    stdout_bytes: 16 * 1024,
};

/// Variabile d'ambiente che indica quale git usare.
const EXPLICIT_GIT_VARIABLE: &str = "TALEA_GIT";

/// Dove cercare git. È un valore a sé per poter provare la ricerca senza toccare il PC.
#[derive(Debug, Clone)]
pub struct SearchEnvironment {
    /// Git scelto dall'utente: se indicato è l'unico considerato.
    pub explicit: Option<PathBuf>,
    /// Valore della variabile PATH.
    pub path: OsString,
    /// Cartelle tipiche, utili quando un'app grafica riceve un PATH incompleto.
    pub known_folders: Vec<PathBuf>,
    /// Variabili da dare a ogni comando di git. Servono alle prove, che non devono dipendere dalla
    /// configurazione del PC né modificarla.
    pub variables: Vec<(&'static str, OsString)>,
}

impl SearchEnvironment {
    pub fn from_process() -> Self {
        Self {
            explicit: env::var_os(EXPLICIT_GIT_VARIABLE).map(PathBuf::from),
            path: env::var_os("PATH").unwrap_or_default(),
            known_folders: known_folders(),
            variables: Vec::new(),
        }
    }

    fn candidates(&self) -> Vec<PathBuf> {
        if let Some(explicit) = &self.explicit {
            return vec![explicit.clone()];
        }
        env::split_paths(&self.path)
            .chain(self.known_folders.iter().cloned())
            // Una voce relativa farebbe eseguire un `git` messo nella cartella corrente.
            .filter(|folder| folder.is_absolute())
            .map(|folder| folder.join(EXECUTABLE))
            .collect()
    }
}

#[cfg(windows)]
fn known_folders() -> Vec<PathBuf> {
    let installed = |variable: &str, relative: &str| {
        env::var_os(variable).map(|base| PathBuf::from(base).join(relative))
    };
    [
        installed("ProgramFiles", r"Git\cmd"),
        installed("LOCALAPPDATA", r"Programs\Git\cmd"),
        installed("ProgramFiles(x86)", r"Git\cmd"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(unix)]
fn known_folders() -> Vec<PathBuf> {
    ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
        .map(PathBuf::from)
        .to_vec()
}

/// Git trovato sul PC, di versione adatta e pronto da avviare.
#[derive(Debug, Clone)]
pub struct GitInstallation {
    executable: PathBuf,
    path: OsString,
    version: GitVersion,
    reading_console: Console,
    variables: Vec<(&'static str, OsString)>,
}

impl GitInstallation {
    pub async fn find(environment: &SearchEnvironment) -> Result<Self, GitError> {
        let candidates = environment.candidates();
        let Some(found) = candidates
            .iter()
            .find(|candidate| candidate.is_file())
            .cloned()
        else {
            return Err(GitError::NotFound {
                searched: candidates,
            });
        };
        let (version, exec_path) =
            tokio::try_join!(probe(&found, "version"), probe(&found, "--exec-path"))?;
        let version = GitVersion::parse(&version).ok_or_else(|| GitError::InvalidOutput {
            command: "version",
            reason: version.clone(),
        })?;
        if version < GitVersion::MINIMUM {
            return Err(GitError::UnsupportedVersion {
                found: version,
                minimum: GitVersion::MINIMUM,
            });
        }
        let direct = DirectExecutable::beside(Path::new(exec_path.trim()));
        let variables = environment.variables.clone();
        Ok(match direct {
            Some(direct) => Self {
                path: direct.extend_path(&environment.path),
                executable: direct.executable,
                version,
                reading_console: Console::Absent,
                variables,
            },
            None => Self {
                executable: found,
                path: environment.path.clone(),
                version,
                // Su Windows potrebbe essere un avviatore, che lancia a sua volta git.
                reading_console: Console::Hidden,
                variables,
            },
        })
    }

    pub fn executable(&self) -> &Path {
        &self.executable
    }

    /// PATH per i comandi che possono avviare altri programmi: hook, `ssh`, helper delle
    /// credenziali. Le letture non lo ricevono.
    pub fn path(&self) -> &OsStr {
        &self.path
    }

    /// Shell a cui git affida i comandi scritti nella configurazione dell'utente.
    pub fn shell(&self) -> PathBuf {
        if cfg!(not(windows)) {
            return PathBuf::from("/bin/sh");
        }
        let folders = env::split_paths(&self.path);
        let mut shells = folders.map(|folder| folder.join("sh.exe"));
        let found = shells.find(|shell| shell.is_absolute() && shell.is_file());
        found.unwrap_or_else(|| PathBuf::from("sh.exe"))
    }

    pub fn version(&self) -> GitVersion {
        self.version
    }

    pub(crate) fn reading_console(&self) -> Console {
        self.reading_console
    }

    pub(crate) fn variables(&self) -> impl Iterator<Item = (Cow<'static, str>, OsString)> {
        let variables = self.variables.iter();
        variables.map(|(name, value)| (Cow::from(*name), value.clone()))
    }
}

async fn probe(executable: &Path, argument: &'static str) -> Result<String, GitError> {
    let output = process::run(ProcessRequest {
        program: executable,
        arguments: vec![argument.into()],
        directory: None,
        set_variables: vec![("LC_ALL".into(), "C".into())],
        removed_variables: &[],
        limits: PROBE_LIMITS,
        console: Console::Hidden,
        bond: Bond::Tied,
        input: Vec::new(),
        gate: None,
        companion: None,
    })
    .await
    .map_err(|error| GitError::from_process(argument, error))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(GitError::Failed {
            command: argument.to_owned(),
            exit_code: output.status.code(),
            stderr: output.stderr,
        })
    }
}

/// Eseguibile reale di Git for Windows.
///
/// `cmd\git.exe` è solo un avviatore: prepara il PATH e lancia questo, quasi raddoppiando il
/// tempo di ogni comando. Chiamandolo direttamente il PATH va completato qui, altrimenti git
/// non trova `sh` e smettono di funzionare hook, alias e helper delle credenziali.
struct DirectExecutable {
    executable: PathBuf,
    folders: [PathBuf; 2],
}

impl DirectExecutable {
    /// Cerca a partire dalla cartella dei comandi interni, `<git>\mingw64\libexec\git-core`.
    fn beside(exec_path: &Path) -> Option<Self> {
        if !cfg!(windows) {
            return None;
        }
        let platform = exec_path.parent()?.parent()?;
        let programs = platform.join("bin");
        let shell_tools = platform.parent()?.join("usr").join("bin");
        let executable = programs.join(EXECUTABLE);
        let is_complete = executable.is_file() && shell_tools.join("sh.exe").is_file();
        is_complete.then_some(Self {
            executable,
            folders: [programs, shell_tools],
        })
    }

    fn extend_path(&self, path: &OsStr) -> OsString {
        let folders = self.folders.iter().cloned().chain(env::split_paths(path));
        // Un PATH con una voce non rappresentabile resta com'è: git funziona comunque, tranne
        // gli helper.
        env::join_paths(folders).unwrap_or_else(|_| path.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{EXECUTABLE, SearchEnvironment};

    fn absolute(name: &str) -> PathBuf {
        let root = if cfg!(windows) { r"C:\" } else { "/" };
        PathBuf::from(root).join(name)
    }

    #[test]
    fn explicit_git_excludes_every_other_location() {
        let environment = SearchEnvironment {
            explicit: Some(absolute("custom-git")),
            path: absolute("bin").into_os_string(),
            known_folders: vec![absolute("known")],
            variables: Vec::new(),
        };
        assert_eq!(environment.candidates(), [absolute("custom-git")]);
    }

    #[test]
    fn relative_entries_of_path_are_ignored() {
        let path = std::env::join_paths([PathBuf::from("."), absolute("bin")]).unwrap();
        let environment = SearchEnvironment {
            explicit: None,
            path,
            known_folders: vec![absolute("known")],
            variables: Vec::new(),
        };
        assert_eq!(
            environment.candidates(),
            [
                absolute("bin").join(EXECUTABLE),
                absolute("known").join(EXECUTABLE)
            ]
        );
    }
}
