//! Ciò che hanno in comune le operazioni che modificano un repository.

mod attempt;
mod branch_names;
mod branches;
mod changed_files;
mod commit;
mod conflict_return;
mod conflicts;
mod discard;
mod discard_lines;
mod exact_copies;
mod half_written;
mod hidden;
mod in_the_way;
mod interrupted;
mod kept_in_trash;
mod local_work;
mod loose;
mod merge_obstacles;
mod merging;
mod movers;
mod moving;
mod obstacles;
mod parking;
mod paused;
mod receiving;
mod remotes;
mod replaying;
mod resetting;
mod returning;
mod rules;
mod shape;
mod stash;
mod tags;
mod trash;
mod turn;
mod unregistered;
mod work_return;
mod work_trees;

pub use self::attempt::{Plan, attempt};
pub use self::branch_names::{BranchDeletion, delete_branch, delete_merged_branch, rename_branch};
pub use self::branches::{
    StartOfBranch, create_branch, detach_head, switch_branch, switch_branch_at, track_branch,
};
pub use self::commit::{CommitOutcome, NewCommit, commit_changes};
pub use self::conflict_return::ConflictReturn;
pub use self::conflicts::{
    choose_version, reopen_for_editing, reopen_if_chosen, resolve_as_composed, resolve_as_edited,
};
pub use self::discard::{discard_everything, discard_files};
pub use self::discard_lines::discard_chosen_lines;
pub use self::exact_copies::ExactCopies;
pub use self::interrupted::return_interrupted;
pub use self::local_work::{ChangedFiles, LocalWork, Scope, choose, parse_all};
pub use self::merging::{Incoming, advance_to, fast_forward_to, merge_branch};
pub use self::moving::ChangeOutcome;
pub use self::parking::{
    LocalChanges, Parked, Reason, WaitingChanges, WaitingStashes, read_waiting_stashes,
};
pub use self::paused::{Abandonment, abandon_paused, continue_paused, skip_paused};
pub use self::receiving::{FoundAt, PullOutcome, WantedPull, receive};
pub use self::remotes::{
    add_remote, change_remote_url, find_followed, follow_branch, remove_remote, rename_remote,
};
pub use self::replaying::{pick_commit, rebase_onto};
pub use self::resetting::{reset_to, reset_to_and_discard};
pub use self::returning::{ReturningWork, forget_choice};
pub use self::rules::OtherRules;
pub use self::stash::{
    apply_kept_stash, drop_kept_stash, pop_kept_stash, stash_everything, stop_offering,
};
pub use self::tags::{create_new_tag, delete_known_tag};
pub use self::trash::TrashCan;
pub use self::turn::ChangeTurn;
pub use self::unregistered::{Fate, telling_of_copies};
pub use self::work_return::WorkReturn;
pub use self::work_trees::{
    add_linked_folder, is_linked, is_open_elsewhere, remove_folder, remove_linked_folder,
};
