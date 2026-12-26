//! Ciò che hanno in comune le operazioni che modificano un repository.

mod commit;
mod discard;
mod trash;
mod turn;

pub use self::commit::{CommitOutcome, NewCommit, commit_changes};
pub use self::discard::{discard_everything, discard_files};
pub use self::trash::TrashCan;
pub use self::turn::ChangeTurn;
