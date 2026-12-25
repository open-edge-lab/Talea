//! Tipi di dominio, errori e costanti comuni a tutto Talea.
//!
//! Questo crate non fa I/O: descrive soltanto ciò che gli altri leggono, calcolano e mostrano.

pub mod commit_id;
pub mod error;
pub mod history;
pub mod product;
pub mod references;
pub mod repository;
pub mod risk;
pub mod status;

pub use commit_id::CommitId;
pub use error::{AppError, ErrorCode, OperationError, RequestId};
pub use references::{LinkedWorkTree, LocalBranch, References, RemoteBranch, Stash, Tag};
pub use repository::{Head, Repository, RepositoryId, RepositoryLayout};
pub use risk::Risk;
pub use status::{ChangeKind, ConflictKind, ConflictedFile, FileChange, Upstream, WorkTreeStatus};
