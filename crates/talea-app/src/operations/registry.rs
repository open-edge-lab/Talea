//! Tutte le operazioni, una dopo l'altra.

use crate::operation::OperationVisitor;

/// Presenta tutte le operazioni a chi ne ha bisogno.
pub fn visit_all(visitor: &mut impl OperationVisitor) {
    visit_services(visitor);
    visit_repositories(visitor);
}

/// Ciò che riguarda GitHub e GitLab.
fn visit_services(visitor: &mut impl OperationVisitor) {
    visitor.visit::<super::AccountAwaitInput>();
    visitor.visit::<super::AccountConnectInput>();
    visitor.visit::<super::AccountConnectWithTokenInput>();
    visitor.visit::<super::AccountDisconnectInput>();
    visitor.visit::<super::AccountInterruptInput>();
    visitor.visit::<super::AccountListInput>();
    visitor.visit::<super::ChangeRequestCheckOutInput>();
    visitor.visit::<super::ChangeRequestFetchInput>();
    visitor.visit::<super::ChangeRequestListInput>();
    visitor.visit::<super::ChangeRequestReadInput>();
    visitor.visit::<super::PageOpenInput>();
    visitor.visit::<super::ProjectListInput>();
}

/// Ciò che riguarda i repository di questo computer.
fn visit_repositories(visitor: &mut impl OperationVisitor) {
    visitor.visit::<super::AppInfoInput>();
    visitor.visit::<super::BranchCreateInput>();
    visitor.visit::<super::BranchDeleteInput>();
    visitor.visit::<super::BranchDeleteUnmergedInput>();
    visitor.visit::<super::BranchFollowInput>();
    visitor.visit::<super::BranchRenameInput>();
    visitor.visit::<super::BranchResetInput>();
    visitor.visit::<super::BranchResetHardInput>();
    visitor.visit::<super::BranchSwitchInput>();
    visitor.visit::<super::BranchTrackInput>();
    visitor.visit::<super::CommandsReadInput>();
    visitor.visit::<super::CommitAmendInput>();
    visitor.visit::<super::CommitCherryPickInput>();
    visitor.visit::<super::CommitCreateInput>();
    visitor.visit::<super::CommitFilesInput>();
    visitor.visit::<super::CommitInterruptInput>();
    visitor.visit::<super::CommitLineCountsInput>();
    visitor.visit::<super::CommitRevertInput>();
    visitor.visit::<super::CommitShowInput>();
    visitor.visit::<super::ConflictChooseInput>();
    visitor.visit::<super::ConflictOpenEditorInput>();
    visitor.visit::<super::ConflictReopenInput>();
    visitor.visit::<super::ConflictResolveInput>();
    visitor.visit::<super::DiffCommitInput>();
    visitor.visit::<super::DiffConflictedInput>();
    visitor.visit::<super::DiffStagedInput>();
    visitor.visit::<super::DiffUnstagedInput>();
    visitor.visit::<super::DiffUntrackedInput>();
    visitor.visit::<super::DiscardAllInput>();
    visitor.visit::<super::DiscardFilesInput>();
    visitor.visit::<super::DiscardLinesInput>();
    visitor.visit::<super::EditorChooseInput>();
    visitor.visit::<super::EditorListInput>();
    visitor.visit::<super::HeadDetachInput>();
    visitor.visit::<super::HistoryAuthorsInput>();
    visitor.visit::<super::HistoryColorsInput>();
    visitor.visit::<super::HistoryFindInput>();
    visitor.visit::<super::HistoryLocateInput>();
    visitor.visit::<super::HistoryPublishedInput>();
    visitor.visit::<super::HistoryRowsInput>();
    visitor.visit::<super::IdentityReadInput>();
    visitor.visit::<super::IdentitySaveInput>();
    visitor.visit::<super::MergeFastForwardInput>();
    visitor.visit::<super::MergeStartInput>();
    visitor.visit::<super::NetworkAnswerInput>();
    visitor.visit::<super::NetworkInterruptInput>();
    visitor.visit::<super::NetworkReadInput>();
    visitor.visit::<super::PausedAbortInput>();
    visitor.visit::<super::PausedContinueInput>();
    visitor.visit::<super::PausedSkipInput>();
    visitor.visit::<super::PullMergeInput>();
    visitor.visit::<super::PullRebaseInput>();
    visitor.visit::<super::PullStartInput>();
    visitor.visit::<super::PushBranchInput>();
    visitor.visit::<super::PushPublishInput>();
    visitor.visit::<super::PushTagInput>();
    visitor.visit::<super::PushReadOverwrittenInput>();
    visitor.visit::<super::PushOverwriteInput>();
    visitor.visit::<super::PushReadDeletedInput>();
    visitor.visit::<super::PushDeleteBranchInput>();
    visitor.visit::<super::PushDeleteTagInput>();
    visitor.visit::<super::RebaseStartInput>();
    visitor.visit::<super::RefsDistancesInput>();
    visitor.visit::<super::RefsKnownInput>();
    visitor.visit::<super::RefsListInput>();
    visitor.visit::<super::RefsRelationInput>();
    visitor.visit::<super::RemoteAddInput>();
    visitor.visit::<super::RemoteChangeUrlInput>();
    visitor.visit::<super::RemoteConfirmInput>();
    visitor.visit::<super::RemoteFetchInput>();
    visitor.visit::<super::RemoteListInput>();
    visitor.visit::<super::RemoteRemoveInput>();
    visitor.visit::<super::RemoteRenameInput>();
    visitor.visit::<super::RepoDistrustInput>();
    visitor.visit::<super::RepoForgetInput>();
    visitor.visit::<super::RepoOpenInput>();
    visitor.visit::<super::RepoCloneInput>();
    visitor.visit::<super::RepoProgramsInput>();
    visitor.visit::<super::RepoRecentInput>();
    visitor.visit::<super::RepoStatusInput>();
    visitor.visit::<super::RepoTrustInput>();
    visitor.visit::<super::StageFilesInput>();
    visitor.visit::<super::StageLinesInput>();
    visitor.visit::<super::StashApplyInput>();
    visitor.visit::<super::StashDropInput>();
    visitor.visit::<super::StashPopInput>();
    visitor.visit::<super::StashPushInput>();
    visitor.visit::<super::TagCreateInput>();
    visitor.visit::<super::TagDeleteInput>();
    visitor.visit::<super::UndoLastInput>();
    visitor.visit::<super::UndoNextInput>();
    visitor.visit::<super::UnstageFilesInput>();
    visitor.visit::<super::UnstageLinesInput>();
    visitor.visit::<super::WaitingForgetInput>();
    visitor.visit::<super::WaitingReadInput>();
    visitor.visit::<super::WorktreeAddInput>();
    visitor.visit::<super::WorktreeRemoveInput>();
}
