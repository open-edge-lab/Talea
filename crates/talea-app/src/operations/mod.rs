//! Elenco delle operazioni: per aggiungerne una servono un file e una riga qui sotto.

mod app_info;
mod repo_open;
mod repo_status;

pub use app_info::{AppInfo, AppInfoInput, GitInfo};
pub use repo_open::RepoOpenInput;
pub use repo_status::RepoStatusInput;

use crate::operation::OperationVisitor;

/// Presenta tutte le operazioni a chi ne ha bisogno.
pub fn visit_all(visitor: &mut impl OperationVisitor) {
    visitor.visit::<AppInfoInput>();
    visitor.visit::<RepoOpenInput>();
    visitor.visit::<RepoStatusInput>();
}
