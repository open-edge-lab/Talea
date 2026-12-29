//! Le operazioni di Talea e tutto ciò che serve a eseguirle, qualunque sia l'interfaccia.

mod accounts;
mod addresses;
mod app;
mod browser;
mod changes;
mod cloning;
mod editor;
mod folder_access;
mod folders;
pub mod history;
mod logging;
mod network;
mod open_repositories;
mod operation;
pub mod operations;
mod parts;
mod private_folder;
mod pulling;
mod pushing;
mod repo_queue;
mod requests;
mod settings;
mod state;
mod undo;
mod watch;

pub use accounts::{HostingServices, Vault};
pub use app::App;
pub use browser::Browser;
pub use changes::{CommitOutcome, TrashCan};
pub use editor::{EditorEnvironment, KnownEditor};
pub use folder_access::FolderAccess;
pub use folders::{AppFolders, FoldersError, home_folder};
pub use logging::{LogGuard, LoggingError, start_logging};
pub use network::{NetworkActivity, ask_for_git};
pub use operation::{Operation, OperationVisitor};
pub use parts::AppParts;
pub use settings::{RecentRepository, Settings};
pub use state::AppState;
/// Da chiamare un istante prima di chiudere Talea, dopo [`App::finish_changes`].
pub use talea_git::stop_starting_programs;
pub use undo::UndoLabel;
pub use watch::{RepositoryChange, RepositoryWatch};
