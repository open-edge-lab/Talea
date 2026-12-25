//! Le operazioni di Talea e tutto ciò che serve a eseguirle, qualunque sia l'interfaccia.

mod app;
mod folder_access;
mod folders;
pub mod history;
mod logging;
mod open_repositories;
mod operation;
pub mod operations;
mod private_folder;
mod repo_queue;
mod settings;
mod state;
mod watch;

pub use app::App;
pub use folder_access::FolderAccess;
pub use folders::{AppFolders, FoldersError, home_folder};
pub use logging::{LogGuard, LoggingError, start_logging};
pub use operation::{Operation, OperationVisitor};
pub use settings::{RecentRepository, Settings};
pub use state::AppState;
pub use watch::{RepositoryChange, RepositoryWatch};
