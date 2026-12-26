//! Avvio di un editor, che poi va avanti per conto suo.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use talea_core::{ErrorCode, OperationError};
use tokio::process::Command;

/// Un comando sbagliato finisce subito. Uno giusto resta aperto, o consegna il file a un editor già
/// aperto e finisce bene.
const FIRST_LOOK: Duration = Duration::from_millis(700);

/// Come avviare un editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    Program(PathBuf),
    /// Applicazione di macOS, che si apre con `open`.
    Application(PathBuf),
    /// Comando scritto dall'utente nella configurazione di git, che lo affida a una shell.
    Command {
        shell: PathBuf,
        path: OsString,
        command: String,
    },
}

impl Launch {
    pub async fn open(&self, file: &Path) -> Result<(), OperationError> {
        let failure = |reason: String| {
            let detail = format!("{self} could not open the file: {reason}");
            OperationError::new(ErrorCode::EditorNotStarted, detail)
        };
        let mut command = self.command(file);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        detach(&mut command);
        let mut editor = command
            .spawn()
            .map_err(|error| failure(error.to_string()))?;
        match tokio::time::timeout(FIRST_LOOK, editor.wait()).await {
            Ok(Ok(status)) if !status.success() => Err(failure(status.to_string())),
            Ok(Err(error)) => Err(failure(error.to_string())),
            Ok(Ok(_)) => Ok(()),
            Err(_) => {
                // È aperto. Qualcuno deve comunque aspettarne la fine, o su Unix resterebbe fra i processi.
                tokio::spawn(async move { editor.wait().await });
                Ok(())
            }
        }
    }

    fn command(&self, file: &Path) -> Command {
        match self {
            Self::Program(program) => {
                let mut command = Command::new(program);
                command.arg(file);
                command
            }
            Self::Application(application) => {
                let mut command = Command::new("open");
                command.arg("-a").arg(application).arg(file);
                command
            }
            Self::Command {
                shell,
                path,
                command: written,
            } => {
                // Come fa git: il file è un argomento a parte, e il suo nome non viene interpretato.
                let mut command = Command::new(shell);
                let script = format!("{written} \"$@\"");
                command.arg("-c").arg(script).arg(written).arg(file);
                command.env("PATH", path);
                command
            }
        }
    }
}

impl std::fmt::Display for Launch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Program(place) | Self::Application(place) => {
                write!(formatter, "{}", place.display())
            }
            Self::Command { command, .. } => formatter.write_str(command),
        }
    }
}

/// Un comando scritto per il terminale non deve far comparire una console vuota.
#[cfg(windows)]
fn detach(command: &mut Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

/// L'editor resta aperto anche se si chiude il terminale da cui è partita Talea.
#[cfg(unix)]
fn detach(command: &mut Command) {
    command.process_group(0);
}
