//! Tipi di dominio, errori e costanti comuni a tutto Talea.
//!
//! Questo crate non fa I/O: descrive soltanto ciò che gli altri leggono, calcolano e mostrano.

pub mod authoring;
pub mod commit_details;
pub mod commit_id;
pub mod commit_summary;
pub mod conflict_content;
mod difference;
pub mod error;
pub mod first_files;
pub mod history;
pub mod hosting;
pub mod logged_command;
pub mod network_question;
pub mod paused;
pub mod product;
pub mod program;
pub mod pull;
pub mod push;
pub mod reference_name;
pub mod references;
pub mod remote;
pub mod remote_address;
pub mod repository;
pub mod repository_path;
pub mod risk;
pub mod selection;
pub mod status;
pub mod transfer;

pub use authoring::{
    CommitMessage, Identity, IdentityScope, InvalidIdentity, InvalidMessage, KnownIdentity,
    WrittenIdentity,
};
pub use commit_details::{ChangedLines, CommitDetails, LineCount, Signature};
pub use commit_id::CommitId;
pub use commit_summary::{CommitSummary, MissingCommits};
pub use conflict_content::{
    ConflictContent, ConflictPart, ConflictSource, ConflictVersion, LineEnding, TextEncoding,
    WholeReason,
};
pub use difference::{DifferencePart, FileDifference, PartKind, is_binary};
pub use error::{AppError, ErrorCode, OperationError, RequestId};
pub use first_files::FirstFiles;
pub use hosting::{
    AccountState, ChangeRequest, ChangeRequestList, ChangeRequestSummary, Check, CheckState,
    ChecksState, CommitPicture, ConnectedAccount, CreatedRequest, HostingService, InvalidPictureId,
    InvalidProjectPath, InvalidServerAddress, MergeObstacle, MergeWay, Opinion, Person, Picture,
    PictureId, PictureKind, Project, ProjectPage, ProjectPath, ProjectPlace, RequestSource,
    RequestState, RequestTarget, Review, Reviewer, ServerAddress, Verdict,
};
pub use logged_command::{CommandEnding, CommandOutcome, LoggedCommand};
pub use network_question::{NetworkQuestion, QuestionAbout, QuestionAnswer, SecretText};
pub use paused::PausedOperation;
pub use program::{Program, ProgramKind};
pub use pull::PullWay;
pub use push::{RemoteDifference, RemotePlace};
pub use reference_name::{AnyBranch, InvalidReferenceName, ReferenceName};
pub use references::{LinkedWorkTree, LocalBranch, References, RemoteBranch, Stash, Tag};
pub use remote::{LeftOutName, Remote, WhyLeftOut};
pub use remote_address::{
    InvalidRemoteAddress, LONGEST_ADDRESS, RemoteAddress, WrittenAccount, end_of_account,
    has_clear_server, is_decoded_by_git, is_misread_by_git, local_folder_in,
};
pub use repository::{Head, Repository, RepositoryId, RepositoryLayout};
pub use repository_path::{ChosenFiles, NoFileChosen, PathOutsideRepository, RepositoryPath};
pub use risk::Risk;
pub use selection::{ChosenLines, DifferenceVersion, PatchLine, Selection};
pub use status::{
    ChangeKind, ConflictKind, ConflictSide, ConflictedFile, FileChange, Resolution,
    ResolvedConflict, Upstream, WorkTreeStatus,
};
pub use transfer::{Transfer, TransferPhase};
