//! Elenco delle operazioni: per aggiungerne una servono un file e una riga qui sotto.

mod app_info;
mod commit_files;
mod commit_line_counts;
mod commit_show;
mod diff_commit;
mod diff_conflicted;
mod diff_staged;
mod diff_unstaged;
mod diff_untracked;
mod history_authors;
mod history_colors;
mod history_find;
mod history_locate;
mod history_rows;
mod refs_distances;
mod refs_known;
mod refs_list;
mod repo_distrust;
mod repo_forget;
mod repo_open;
mod repo_programs;
mod repo_recent;
mod repo_status;
mod repo_trust;
mod stage_files;
mod unstage_files;

pub use app_info::{AppInfo, AppInfoInput, GitInfo};
pub use commit_files::CommitFilesInput;
pub use commit_line_counts::CommitLineCountsInput;
pub use commit_show::CommitShowInput;
pub use diff_commit::DiffCommitInput;
pub use diff_conflicted::DiffConflictedInput;
pub use diff_staged::DiffStagedInput;
pub use diff_unstaged::DiffUnstagedInput;
pub use diff_untracked::DiffUntrackedInput;
pub use history_authors::HistoryAuthorsInput;
pub use history_colors::{BranchColor, HistoryColorsInput};
pub use history_find::{HistoryFindInput, HistoryMatches};
pub use history_locate::{HistoryLocateInput, HistoryPlace};
pub use history_rows::HistoryRowsInput;
pub use refs_distances::{BranchDistance, RefsDistancesInput};
pub use refs_known::RefsKnownInput;
pub use refs_list::RefsListInput;
pub use repo_distrust::RepoDistrustInput;
pub use repo_forget::RepoForgetInput;
pub use repo_open::RepoOpenInput;
pub use repo_programs::{ProgramUse, RepoProgramsInput};
pub use repo_recent::RepoRecentInput;
pub use repo_status::RepoStatusInput;
pub use repo_trust::RepoTrustInput;
pub use stage_files::StageFilesInput;
pub use unstage_files::UnstageFilesInput;

use crate::operation::OperationVisitor;

/// Presenta tutte le operazioni a chi ne ha bisogno.
pub fn visit_all(visitor: &mut impl OperationVisitor) {
    visitor.visit::<AppInfoInput>();
    visitor.visit::<CommitFilesInput>();
    visitor.visit::<CommitLineCountsInput>();
    visitor.visit::<CommitShowInput>();
    visitor.visit::<DiffCommitInput>();
    visitor.visit::<DiffConflictedInput>();
    visitor.visit::<DiffStagedInput>();
    visitor.visit::<DiffUnstagedInput>();
    visitor.visit::<DiffUntrackedInput>();
    visitor.visit::<HistoryAuthorsInput>();
    visitor.visit::<HistoryColorsInput>();
    visitor.visit::<HistoryFindInput>();
    visitor.visit::<HistoryLocateInput>();
    visitor.visit::<HistoryRowsInput>();
    visitor.visit::<RefsDistancesInput>();
    visitor.visit::<RefsKnownInput>();
    visitor.visit::<RefsListInput>();
    visitor.visit::<RepoDistrustInput>();
    visitor.visit::<RepoForgetInput>();
    visitor.visit::<RepoOpenInput>();
    visitor.visit::<RepoProgramsInput>();
    visitor.visit::<RepoRecentInput>();
    visitor.visit::<RepoStatusInput>();
    visitor.visit::<RepoTrustInput>();
    visitor.visit::<StageFilesInput>();
    visitor.visit::<UnstageFilesInput>();
}

#[cfg(test)]
mod tests;
