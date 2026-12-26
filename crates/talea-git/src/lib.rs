//! Avvia il `git` installato e trasforma il suo output in tipi di dominio.

mod changes;
mod commit;
mod difference;
mod discover;
mod error;
mod filters;
mod history;
mod locate;
mod process;
mod references;
mod runner;
mod status;
mod text;
mod version;
mod work_trees;

pub use commit::{read_commit, read_commit_files, read_commit_line_counts};
pub use difference::{
    ComparedFile, read_commit_difference, read_conflicted_difference, read_staged_difference,
    read_unstaged_difference, read_untracked_file,
};
pub use discover::discover_repository;
pub use error::GitError;
pub use filters::{read_filter_commands, uses_filters};
pub use history::{read_commits_changing, read_history};
pub use locate::{GitInstallation, SearchEnvironment};
pub use references::read_references;
pub use runner::{Git, Reading};
pub use status::read_status;
pub use version::GitVersion;
