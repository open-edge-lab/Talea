//! Tipi di dominio, errori e costanti comuni a tutto Talea.
//!
//! Questo crate non fa I/O: descrive soltanto ciò che gli altri leggono, calcolano e mostrano.

pub mod commit_details;
pub mod commit_id;
pub mod difference;
pub mod error;
pub mod filter_command;
pub mod history;
pub mod product;
pub mod references;
pub mod repository;
pub mod repository_path;
pub mod risk;
pub mod status;

pub use commit_details::{ChangedLines, CommitDetails, LineCount, Signature};
pub use commit_id::CommitId;
pub use difference::{DifferencePart, FileDifference, PartKind};
pub use error::{AppError, ErrorCode, OperationError, RequestId};
pub use filter_command::FilterCommand;
pub use references::{LinkedWorkTree, LocalBranch, References, RemoteBranch, Stash, Tag};
pub use repository::{Head, Repository, RepositoryId, RepositoryLayout};
pub use repository_path::{PathOutsideRepository, RepositoryPath};
pub use risk::Risk;
pub use status::{ChangeKind, ConflictKind, ConflictedFile, FileChange, Upstream, WorkTreeStatus};
