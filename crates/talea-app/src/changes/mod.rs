//! Ciò che hanno in comune le operazioni che modificano un repository.

mod commit;
mod discard;
mod discard_lines;
mod trash;
mod turn;

pub use self::commit::{CommitOutcome, NewCommit, commit_changes};
pub use self::discard::{discard_everything, discard_files};
pub use self::discard_lines::discard_chosen_lines;
pub use self::trash::TrashCan;
pub use self::turn::ChangeTurn;
