//! Elenco delle operazioni: per aggiungerne una servono un file e una riga qui sotto.

mod app_info;
mod history_authors;
mod history_find;
mod history_locate;
mod history_rows;
mod refs_distances;
mod refs_list;
mod repo_open;
mod repo_status;

pub use app_info::{AppInfo, AppInfoInput, GitInfo};
pub use history_authors::HistoryAuthorsInput;
pub use history_find::{HistoryFindInput, HistoryMatches};
pub use history_locate::{HistoryLocateInput, HistoryPlace};
pub use history_rows::HistoryRowsInput;
pub use refs_distances::{BranchDistance, RefsDistancesInput};
pub use refs_list::RefsListInput;
pub use repo_open::RepoOpenInput;
pub use repo_status::RepoStatusInput;

use crate::operation::OperationVisitor;

/// Presenta tutte le operazioni a chi ne ha bisogno.
pub fn visit_all(visitor: &mut impl OperationVisitor) {
    visitor.visit::<AppInfoInput>();
    visitor.visit::<HistoryAuthorsInput>();
    visitor.visit::<HistoryFindInput>();
    visitor.visit::<HistoryLocateInput>();
    visitor.visit::<HistoryRowsInput>();
    visitor.visit::<RefsDistancesInput>();
    visitor.visit::<RefsListInput>();
    visitor.visit::<RepoOpenInput>();
    visitor.visit::<RepoStatusInput>();
}
