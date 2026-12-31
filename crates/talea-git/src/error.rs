//! Fallimenti previsti quando si lavora con git.

use std::io;
use std::path::{Path, PathBuf};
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
    #[error("git does not know the name and email of the author")]
    IdentityUnknown,
    #[error("the commit could not be signed: {reason}")]
    SigningFailed { reason: String },
    /// Git confronta il file dopo averlo convertito, o non è fatto di righe.
    #[error("the lines of {path} cannot be chosen one by one")]
    LinesNotSelectable { path: String },
    #[error("{name} already exists, or another name does not leave room for it")]
    NameTaken { name: String },
    /// Non può essere quello di un file, o git crederebbe che qualcuno stia cambiando un altro nome.
    #[error("no branch or tag can be named {name} on this computer")]
    NameNotAllowed { name: String },
    /// Unendolo potrebbero arrivare i commit dell'altro.
    #[error("on this computer {name} cannot be told apart from another branch of the remote")]
    BranchesConfused { name: String },
    /// Il nome non può essere quello di un file, o un altro programma lo tiene occupato.
    #[error("the branch {name} could not be written on this computer")]
    BranchNotWritten { name: String },
    #[error("some files are still in conflict")]
    ConflictsLeft,
    /// La codifica del file non ha tutti i caratteri del nuovo testo.
    #[error("{path} is not in UTF-8, and cannot hold every character of the new text")]
    CharacterNotAllowed { path: String },
    /// È quello di un'altra cartella di lavoro.
    #[error("the branch {name} is checked out in a work tree")]
    BranchInUse { name: String },
    /// Al posto del file c'è una cartella, o al posto di una sua cartella un file: git li eliminerebbe.
    #[error("something else is in the place of {file}")]
    Obstructed { file: String },
    #[error("{file} still shows both versions")]
    MarkersLeft { file: String },
    #[error("{} is not empty", folder.display())]
    FolderNotEmpty { folder: PathBuf },
    #[error("{} contains changes that are not in any commit", folder.display())]
    WorkTreeHasChanges { folder: PathBuf },
    /// Il repository tiene delle impostazioni fra i suoi file, e git le userebbe prima che l'utente le veda.
    #[error("settings that the repository includes from its files would change half way")]
    SettingsWouldChange,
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
    #[error("{} could not be changed", file.display())]
    File {
        file: PathBuf,
        #[source]
        source: io::Error,
    },
    /// Non è fra quelli del repository.
    #[error("there is no remote named {name:?}")]
    RemoteUnknown { name: String },
    #[error("the remote cannot be reached: {reason}")]
    Unreachable { reason: String },
    #[error("the remote does not exist, or hides it: {reason}")]
    RemoteNotFound { reason: String },
    #[error("the remote refused access: {reason}")]
    AccessDenied { reason: String },
    /// Vedi [`crate::check_kept_apart`].
    #[error("what is known of the remote branches leads to {place}")]
    RemoteBranchesElsewhere { place: String },
    /// Vedi [`crate::check_own_folder`].
    #[error("the branches of the remotes {remote:?} and {other:?} are in the same place")]
    RemotesOverlap { remote: String, other: String },
    /// Il certificato, o la chiave di ssh, non è quello atteso.
    #[error("the identity of the server is not known: {reason}")]
    ServerNotTrusted { reason: String },
    #[error("no git repository in {}", directory.display())]
    NotARepository { directory: PathBuf },
    #[error("{} belongs to another user and git does not trust it", directory.display())]
    NotTrusted { directory: PathBuf },
    #[error("{} has no work tree", directory.display())]
    WithoutWorkTree { directory: PathBuf },
    #[error("the configuration says that the files are in {}, which is not part of the repository", work_tree.display())]
    WorkTreeElsewhere { work_tree: PathBuf },
    #[error("a file of the project could end up among the data of git, in {}", git_dir.display())]
    ExposedGitFolder { git_dir: PathBuf },
}

impl GitError {
    pub(crate) fn file(file: &Path, source: io::Error) -> Self {
        let file = file.to_owned();
        Self::File { file, source }
    }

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
            Self::Failed { stderr, .. } if is_about_a_file(stderr) || is_locked(stderr) => {
                ErrorCode::FileNotWritable
            }
            Self::Communication(_) | Self::Failed { .. } => ErrorCode::GitCommandFailed,
            Self::TimedOut { .. } => ErrorCode::GitTimedOut,
            Self::Interrupted { .. } => ErrorCode::ChangeInterrupted,
            Self::Busy { .. } => ErrorCode::RepositoryBusy,
            Self::Outdated { .. } => ErrorCode::FilesChanged,
            Self::SettingsWouldChange => ErrorCode::SettingsWouldChange,
            Self::LinesNotSelectable { .. } => ErrorCode::LinesNotSelectable,
            Self::File { .. } | Self::BranchNotWritten { .. } => ErrorCode::FileNotWritable,
            Self::IdentityUnknown => ErrorCode::IdentityUnknown,
            Self::ConflictsLeft => ErrorCode::ConflictsLeft,
            Self::CharacterNotAllowed { .. } => ErrorCode::CharacterNotAllowed,
            Self::NameTaken { .. } => ErrorCode::NameTaken,
            Self::NameNotAllowed { .. } => ErrorCode::NameNotAllowed,
            Self::BranchesConfused { .. } => ErrorCode::BranchesConfused,
            Self::Obstructed { .. } => ErrorCode::FileObstructed,
            Self::MarkersLeft { .. } => ErrorCode::ConflictMarkersLeft,
            Self::FolderNotEmpty { .. } => ErrorCode::FolderNotEmpty,
            Self::WorkTreeHasChanges { .. } => ErrorCode::WorkTreeHasChanges,
            Self::BranchInUse { .. } => ErrorCode::BranchInUse,
            Self::SigningFailed { .. } => ErrorCode::SigningFailed,
            Self::OutputTooLarge { .. } | Self::InvalidOutput { .. } => ErrorCode::GitOutputInvalid,
            Self::MissingDirectory { .. } | Self::MissingFile { .. } => ErrorCode::PathNotFound,
            Self::RemoteUnknown { .. } => ErrorCode::RemoteUnknown,
            Self::Unreachable { .. } => ErrorCode::RemoteUnreachable,
            Self::RemoteNotFound { .. } => ErrorCode::RemoteNotFound,
            Self::AccessDenied { .. } => ErrorCode::AccessDenied,
            Self::ServerNotTrusted { .. } => ErrorCode::ServerNotTrusted,
            Self::RemoteBranchesElsewhere { .. } => ErrorCode::RemoteBranchesElsewhere,
            Self::RemotesOverlap { .. } => ErrorCode::RemotesOverlap,
            Self::NotARepository { .. } => ErrorCode::RepositoryNotFound,
            Self::NotTrusted { .. } => ErrorCode::RepositoryNotTrusted,
            Self::WithoutWorkTree { .. } => ErrorCode::RepositoryWithoutWorkTree,
            Self::WorkTreeElsewhere { .. } => ErrorCode::WorkTreeElsewhere,
            Self::ExposedGitFolder { .. } => ErrorCode::GitFolderExposed,
        }
    }
}

/// Vero se il sistema non ha lasciato a git sostituire o eliminare un file di lavoro.
pub(crate) fn is_about_a_file(stderr: &str) -> bool {
    let reasons = [
        // Se deve solo eliminarlo git avvisa e prosegue, e il file resta come se fosse nuovo.
        "unable to unlink",
        "unable to create file",
        "unable to write file",
    ];
    reasons.iter().any(|reason| stderr.contains(reason))
}

/// Vero se un altro programma tiene un file tutto per sé, e non lo si può nemmeno copiare.
fn is_locked(stderr: &str) -> bool {
    stderr.contains("for reading: Permission denied")
}

impl From<GitError> for OperationError {
    fn from(error: GitError) -> Self {
        let mut detail = error.to_string();
        // La causa la conosce solo il sistema: "accesso negato", "disco pieno".
        if let GitError::File { source, .. } = &error {
            detail = format!("{detail}: {source}");
        }
        Self::new(error.code(), detail)
    }
}
