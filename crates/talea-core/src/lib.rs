//! Tipi di dominio, errori e costanti comuni a tutto Talea.
//!
//! Questo crate non fa I/O: descrive soltanto ciò che gli altri leggono, calcolano e mostrano.

pub mod error;
pub mod product;
pub mod repository;
pub mod risk;
pub mod status;

pub use error::{AppError, ErrorCode, OperationError, RequestId};
pub use repository::{CommitId, Head, Repository, RepositoryId, RepositoryLayout};
pub use risk::Risk;
pub use status::{ChangeKind, ConflictKind, ConflictedFile, FileChange, Upstream, WorkTreeStatus};
