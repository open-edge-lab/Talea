//! Avvia il `git` installato e trasforma il suo output in tipi di dominio.

mod changes;
mod commit;
mod difference;
mod discard;
mod discover;
mod error;
mod filters;
mod head;
mod history;
mod identity;
mod locate;
mod new_commit;
mod object_id;
mod paused;
mod process;
mod program_settings;
mod programs;
mod references;
mod runner;
mod saved_files;
mod stage;
mod status;
mod text;
mod version;
mod work_file;
mod work_trees;

pub use commit::{read_commit, read_commit_files, read_commit_line_counts};
pub use difference::{
    ComparedFile, LineChoice, LineDiscard, read_commit_difference, read_conflicted_difference,
    read_line_discard, read_staged_difference, read_unstaged_difference, read_untracked_file,
    stage_lines, unstage_lines, write_work_file,
};
pub use discard::{
    SavedStage, find_obstructed, restore_from_stage, restore_last_commit, restore_stage, save_stage,
};
pub use discover::discover_repository;
pub use error::GitError;
pub use filters::uses_filters;
pub use head::{move_head, read_head};
pub use history::{read_commits_changing, read_history};
pub use identity::{read_identity, save_identity};
pub use locate::{GitInstallation, SearchEnvironment};
pub use new_commit::{CommitAnswer, amend_commit, create_commit};
pub use paused::read_paused;
pub use programs::read_programs;
pub use references::read_references;
pub use runner::{ChangingGit, Git, Reading};
pub use saved_files::{Purpose, SavedFiles};
pub use stage::{stage_files, unstage_files};
pub use status::read_status;
pub use version::GitVersion;
