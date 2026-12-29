//! Togliere un branch o un tag da un remoto.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{
    AnyBranch, CommitId, ErrorCode, MissingCommits, OperationError, ReferenceName, Remote,
    RepositoryId, Risk,
};
use talea_git::{NamedReference, Push, PushAnswer, forget_remote_branch, read_only_in};

use super::connection::{Connection, Destination};
use super::tags::usual_remote;
use crate::network::NamedBy;
use crate::state::AppState;

/// Com'è andata l'eliminazione.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RemoteDeletion {
    Done,
    /// L'aveva già tolto qualcun altro.
    AlreadyGone,
    /// Non è stato tolto nulla: nel remoto non è più quello che ha visto l'utente.
    Changed,
    /// Non è stato tolto nulla: prima l'utente deve vedere a quali indirizzi invia quel remoto.
    Unconfirmed {
        remote: Remote,
    },
    /// Il server non lo permette, per esempio perché è il branch principale.
    Rejected {
        output: String,
    },
    /// Un hook di questo repository ha fermato tutto prima di inviare.
    Refused {
        output: String,
    },
}

/// Un branch di un remoto, per decidere se toglierlo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeletedBranch {
    pub commit: CommitId,
    /// Commit che si trovano solo lì.
    pub only_there: MissingCommits,
}

pub async fn read_deleted(
    state: &AppState,
    id: &RepositoryId,
    branch: &AnyBranch,
    remote: &ReferenceName,
) -> Result<DeletedBranch, OperationError> {
    let repository = state.repository(id).await?;
    let (git, layout) = (state.git().await?, repository.layout());
    let reading = async {
        let known = NamedReference::read_listed(git, layout, branch.full_name()).await?;
        let commit = known.commit().ok_or_else(|| {
            let detail = format!("{branch} does not exist");
            OperationError::new(ErrorCode::RemoteBranchMissing, detail)
        })?;
        let only_there = read_only_in(git, layout, remote.as_str(), branch).await?;
        Ok(DeletedBranch { commit, only_there })
    };
    repository.queue().run(Risk::Read, reading).await
}

/// Toglie un branch dal remoto, se è ancora al commit che ha visto l'utente.
pub async fn delete_branch(
    state: &AppState,
    id: &RepositoryId,
    remote: ReferenceName,
    name: ReferenceName,
    seen: CommitId,
    operation: &'static str,
) -> Result<RemoteDeletion, OperationError> {
    let named_by = NamedBy::User;
    let connection = match Connection::open(state, id, remote.as_str(), named_by, operation).await?
    {
        Destination::Open(connection) => connection,
        Destination::Unconfirmed(remote) => return Ok(RemoteDeletion::Unconfirmed { remote }),
    };
    let answer = connection.push(&Push::branch_deletion(&name, seen)).await?;
    let (network, from) = (connection.network(), remote.as_str());
    if let Some(outcome) = described(answer) {
        return Ok(outcome);
    }
    if network.fetch_branch(from, &name).await?.is_some() {
        return Ok(RemoteDeletion::Changed);
    }
    let branch = AnyBranch::Remote { remote, name };
    forget_remote_branch(network.git(), network.layout(), &branch, seen).await?;
    Ok(RemoteDeletion::AlreadyGone)
}

/// Toglie un tag dal remoto, se è lo stesso che c'è qui. Quello di qui resta.
pub async fn delete_tag(
    state: &AppState,
    id: &RepositoryId,
    remote: Option<&str>,
    name: &ReferenceName,
    operation: &'static str,
) -> Result<RemoteDeletion, OperationError> {
    let (remote, named_by) = usual_remote(state, id, remote).await?;
    let connection = match Connection::open(state, id, &remote, named_by, operation).await? {
        Destination::Open(connection) => connection,
        Destination::Unconfirmed(remote) => return Ok(RemoteDeletion::Unconfirmed { remote }),
    };
    let network = connection.network();
    let (git, layout) = (network.git().reader(), network.layout());
    let tag = NamedReference::read(git, layout, NamedReference::tag(name)).await?;
    let push = Push::tag_deletion(&tag).ok_or_else(|| {
        let detail = format!("there is no tag named {name}");
        OperationError::new(ErrorCode::FilesChanged, detail)
    })?;
    if let Some(outcome) = described(connection.push(&push).await?) {
        return Ok(outcome);
    }
    Ok(if network.is_there(&remote, &tag.name).await? {
        RemoteDeletion::Changed
    } else {
        RemoteDeletion::AlreadyGone
    })
}

/// Niente se nel remoto non c'è ciò che ci si aspettava.
fn described(answer: PushAnswer) -> Option<RemoteDeletion> {
    match answer {
        PushAnswer::Sent(_) | PushAnswer::UpToDate => Some(RemoteDeletion::Done),
        PushAnswer::Rejected { output } => Some(RemoteDeletion::Rejected { output }),
        PushAnswer::Refused { output } => Some(RemoteDeletion::Refused { output }),
        PushAnswer::Behind | PushAnswer::Changed => None,
    }
}
