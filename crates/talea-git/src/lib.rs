//! Avvia il `git` installato e trasforma il suo output in tipi di dominio.

mod arrivals;
mod authorship;
mod branches;
mod changes;
mod checked_out;
mod chosen_versions;
mod clearing;
mod clone;
mod commit;
mod comparison;
mod conflict_change;
mod conflict_parts;
mod conflict_state;
mod conflict_writing;
mod conflicts;
mod credentials;
mod difference;
mod discard;
mod discover;
mod editor;
mod error;
mod exclusive_commits;
#[cfg(feature = "faults")]
pub mod faults;
mod fetch;
mod filters;
mod first_commit;
mod following;
mod foreseen_merge;
mod going_past;
mod half_abandoned;
mod hand_written;
mod hashing;
mod head;
mod hidden_files;
mod history;
mod identity;
mod kept_apart;
mod known_commits;
mod known_contents;
mod known_references;
mod leaving;
mod leftovers;
mod linked_folders;
mod local_settings;
mod locate;
mod maintenance;
mod merge;
mod merge_options;
mod merging_by_line;
mod moved_files;
mod moved_folders;
mod movements;
mod named_references;
mod nested;
mod network_failure;
mod new_commit;
mod new_file;
mod object_id;
mod overwriting;
mod own_message;
mod paused;
mod process;
mod programs;
mod progress;
mod push;
mod received;
mod reference_changes;
mod reference_logs;
mod references;
mod registered;
mod remade_files;
mod remote_names;
mod remotes;
mod replacing;
mod replay;
mod resolved_conflicts;
mod resume;
mod returning;
mod rewrite;
mod runner;
mod saved_files;
mod series;
mod settings;
mod shown_versions;
mod stage;
mod staged_file;
mod stamps;
mod stash;
mod status;
mod steps;
mod switching;
mod taking_back;
mod text;
mod touched;
mod unregistered;
mod version;
mod version_merge;
mod work_file;
mod work_trees;

pub use arrivals::{Arrival, read_arriving};
pub use authorship::{
    checked_out_from, known_contents, moved_from, same_as_staged, same_as_staged_in_any_case,
    staged_as_in, written_from, written_from_any,
};
pub use branches::{
    BranchSettings, count_added_since, count_only_in_branch, count_published, count_unreachable,
    create_branch, delete_branch, read_branch_settings, rename_branch, restore_branch,
};
pub use checked_out::{written_exactly_from, written_from_stage};
pub use chosen_versions::{ChosenVersions, forget_chosen_versions};
pub use clearing::{Clearing, advance_stage, clear_files};
pub use clone::{
    ObjectFormat, RemoteHead, create_repository, read_name_for_remote, read_remote_head,
    read_waiting_branch, start_from, wait_for_first_commit, write_first_files,
};
pub use commit::{read_commit, read_commit_files, read_commit_line_counts};
pub use comparison::read_difference;
pub use conflict_change::{ChangedConflict, ConflictChange, Halfway, LeftFile};
pub use conflict_parts::read_conflict_content;
pub use conflict_state::ConflictState;
pub use conflict_writing::ComposedText;
pub use conflicts::{has_conflict_markers, has_conflicts};
pub use credentials::{
    AccountPlace, KeptAccount, Keychains, Verdict as AccountVerdict, read_silent_ssh,
    would_expose_account,
};
pub use difference::{
    ComparedFile, LineChoice, LineDiscard, read_commit_difference, read_conflicted_difference,
    read_line_discard, read_staged_difference, read_unstaged_difference, read_untracked_file,
    stage_lines, unstage_lines, write_work_file,
};
pub use discard::{
    SavedStage, StagePicture, as_staged, carry_stage, find_obstructed, is_stage, is_stage_empty,
    picture_stage, remove_files, restore_from_stage, restore_stage, save_stage,
};
pub use discover::discover_repository;
pub use editor::read_editor;
pub use error::GitError;
pub use exclusive_commits::{read_added_since, read_missing_from, read_only_in};
pub use fetch::{
    Arrived, fetch, fetch_branch, fetch_commits, fetch_everything, fetch_followed, is_in_remote,
};
pub use filters::{read_filtered, uses_filters};
pub use first_commit::{read_changed_names, read_first_created};
pub use following::{Followed, PullSettings, read_followed, read_pull_settings};
pub use foreseen_merge::{
    Changes, ForeseenMerge, Foresight, can_foresee, foresee_changes, foresee_merge, remake,
};
pub use half_abandoned::{begin_abandoning, end_abandoning, is_half_abandoned};
pub use hand_written::find_hand_written;
pub use hashing::Purpose;
pub use head::{move_head, read_head};
pub use hidden_files::read_hidden;
pub use history::{read_commits_changing, read_history};
pub use identity::{read_identity, save_identity};
pub use kept_apart::{check_kept_apart, check_own_folder};
pub use known_commits::read_absent;
pub use known_contents::KnownContents;
pub use known_references::KnownReferences;
pub use leaving::leave_rebase;
pub use leftovers::{Replayed, count_own_commits, is_already_applied, read_current, read_incoming};
pub use linked_folders::{add_work_tree, read_unregistered, remove_work_tree};
pub use local_settings::{LocalSettings, SettingsChange, read_local_settings};
pub use locate::{GitInstallation, SearchEnvironment};
pub use maintenance::tidy_up;
pub use merge::{
    MergeSource, fast_forward, merge, propose_merge_message, read_common_commits_of,
    read_merge_bases,
};
pub use moved_files::{Journal, LeftAside, return_moved_files};
pub use moved_folders::can_follow_folders;
pub use movements::{HeadMover, Movement, read_last_movement, read_movements, read_movements_of};
pub use named_references::{NamedReference, create_tag, delete_tag};
pub use new_commit::{CommitAnswer, amend_commit, create_commit};
pub use new_file::NewFile;
pub use overwriting::{find_overwritten, find_overwritten_after, find_overwritten_by_first};
pub use own_message::{read_proposed_words, read_words};
pub use paused::{LastMerged, read_autostashes, read_last_merged, read_paused, read_start};
pub use process::stop_starting_programs;
pub use programs::{RepositoryPrograms, read_programs};
pub use push::{
    Push, PushAnswer, PushDestination, Sent, forget_remote_branch, is_own_rewrite,
    keeps_receiving_elsewhere, push, read_destination, remember_destination,
};
pub use received::{Received, Rewritten, read_received};
pub use references::read_references;
pub use registered::{Registered, has_registered_there, read_registered, registered_names};
pub use remade_files::{Remade, staged_as_remade};
pub use remote_names::{RemoteNames, is_forbidden_here};
pub use remotes::{
    RemoteBranches, Remotes, add_remote, change_remote_url, follow_branch, read_remote_branches,
    read_remotes, remove_remote, rename_remote, track_remote_branch,
};
pub use replay::{Pick, Replaying, pick, rebase};
pub use resolved_conflicts::read_resolved;
pub use resume::{Step, forget_leftovers, forget_paused, resume};
pub use returning::{ReturningStash, forget_returning, read_returning, write_returning};
pub use rewrite::Rewrite;
pub use runner::{
    Assistant, ChangingGit, CommandLog, Consent, Git, Network, Origin, Questions, Reach, Reading,
    RecentCommands, on_behalf_of, wait_for_stage, wait_until_stage_is_free,
};
pub use saved_files::SavedFiles;
pub use stage::{announce_again, stage_files, stage_resolved_files, unstage_files};
pub use staged_file::{StagedFile, StagedFiles};
pub use stamps::Stamps;
pub use stash::{
    LeftOut, Reapplied, Settled, StashContent, StashPlace, StashRules, StashVersions, apply_stash,
    create_stash, drop_stash, drop_stash_at, find_absent, is_among_stashes, list_stashes,
    prepare_stash, settle_choices, settle_stash, stash_files, store_stash, write_left_out,
};
pub use status::read_status;
pub use steps::{is_to_be_retried, read_remaining};
pub use switching::{Destination, point_head, reset_branch, switch};
pub use taking_back::take_back;
pub use touched::{Touched, read_patched, read_touched, read_touched_by, read_touched_by_merge};
pub use unregistered::StrippingFilters;
pub use version::GitVersion;
pub use work_file::{folded, is_missing, is_repository, is_work_file, remove_empty_folders};
