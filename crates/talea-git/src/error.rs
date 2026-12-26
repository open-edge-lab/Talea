//! Fallimenti previsti quando si lavora con git.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use talea_core::{ErrorCode, OperationError};
use thiserror::Error;

use crate::process::ProcessError;
use crate::version::GitVersion;

#[derive(Debug, Error)]
pub enum GitError {
    #[error("git was not found; searched {} locations", searched.len())]
    NotFound { searched: Vec<PathBuf> },
    #[error("git {found} is too old, {minimum} or later is required")]
    UnsupportedVersion {
        found: GitVersion,
        minimum: GitVersion,
    },
    #[error("git could not be started")]
    Start(#[source] io::Error),
    #[error("communication with git was interrupted")]
    Communication(#[source] io::Error),
    #[error("git {command} did not finish within {} seconds", limit.as_secs())]
    TimedOut { command: String, limit: Duration },
    #[error("git {command} produced more than {limit_bytes} bytes")]
    OutputTooLarge { command: String, limit_bytes: u64 },
    #[error("git {command} failed with exit code {exit_code:?}: {stderr}")]
    Failed {
        command: String,
        exit_code: Option<i32>,
        stderr: String,
    },
    #[error("git {command} was interrupted by the user")]
    Interrupted { command: String },
    #[error("another program is changing the repository: {} exists", lock.display())]
    Busy { lock: PathBuf },
    /// La richiesta si basava su qualcosa che nel frattempo è cambiato.
    #[error("the files are no longer as they were shown: {reason}")]
    Outdated { reason: String },
    #[error("unexpected output from git {command}: {reason}")]
    InvalidOutput {
        command: &'static str,
        reason: String,
    },
    #[error("{} does not exist", directory.display())]
    MissingDirectory { directory: PathBuf },
    #[error("{} is not a file of the repository", file.display())]
    MissingFile { file: PathBuf },
    #[error("no git repository in {}", directory.display())]
    NotARepository { directory: PathBuf },
    #[error("{} belongs to another user and git does not trust it", directory.display())]
    NotTrusted { directory: PathBuf },
    #[error("{} has no work tree", directory.display())]
    WithoutWorkTree { directory: PathBuf },
}

impl GitError {
    pub(crate) fn from_process(command: &str, error: ProcessError) -> Self {
        let command = command.to_owned();
        match error {
            ProcessError::Start(source) => Self::Start(source),
            ProcessError::Communication(source) => Self::Communication(source),
            ProcessError::TimedOut(limit) => Self::TimedOut { command, limit },
            ProcessError::OutputTooLarge(limit_bytes) => Self::OutputTooLarge {
                command,
                limit_bytes,
            },
            ProcessError::Interrupted => Self::Interrupted { command },
        }
    }

    fn code(&self) -> ErrorCode {
        match self {
            Self::NotFound { .. } | Self::Start(_) => ErrorCode::GitNotFound,
            Self::UnsupportedVersion { .. } => ErrorCode::GitVersionUnsupported,
            Self::Communication(_) | Self::Failed { .. } => ErrorCode::GitCommandFailed,
            Self::TimedOut { .. } => ErrorCode::GitTimedOut,
            Self::Interrupted { .. } => ErrorCode::ChangeInterrupted,
            Self::Busy { .. } => ErrorCode::RepositoryBusy,
            Self::Outdated { .. } => ErrorCode::FilesChanged,
            Self::OutputTooLarge { .. } | Self::InvalidOutput { .. } => ErrorCode::GitOutputInvalid,
            Self::MissingDirectory { .. } | Self::MissingFile { .. } => ErrorCode::PathNotFound,
            Self::NotARepository { .. } => ErrorCode::RepositoryNotFound,
            Self::NotTrusted { .. } => ErrorCode::RepositoryNotTrusted,
            Self::WithoutWorkTree { .. } => ErrorCode::RepositoryWithoutWorkTree,
        }
    }
}

impl From<GitError> for OperationError {
    fn from(error: GitError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}
