//! Ciò che hanno in comune le operazioni che modificano un repository.

mod attempt;
mod branches;
mod commit;
mod discard;
mod discard_lines;
mod local_work;
mod moving;
mod parking;
mod stash;
mod tags;
mod trash;
mod turn;
mod work_trees;

pub use self::branches::{
    BranchDeletion, StartOfBranch, create_branch, delete_branch, delete_merged_branch, detach_head,
    rename_branch, switch_branch, track_branch,
};
pub use self::commit::{CommitOutcome, NewCommit, commit_changes};
pub use self::discard::{discard_everything, discard_files};
pub use self::discard_lines::discard_chosen_lines;
pub use self::local_work::changed_files;
pub use self::moving::ChangeOutcome;
pub use self::parking::{LocalChanges, clear_local_changes};
pub use self::stash::{apply_kept_stash, drop_kept_stash, pop_kept_stash, stash_everything};
pub use self::tags::{create_new_tag, delete_known_tag};
pub use self::trash::TrashCan;
pub use self::turn::ChangeTurn;
pub use self::work_trees::{add_linked_folder, remove_linked_folder};
