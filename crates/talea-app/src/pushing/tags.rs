//! Inviare un tag.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{ErrorCode, OperationError, ReferenceName, Remote, RepositoryId};
use talea_git::{NamedReference, Push, PushAnswer};

use super::connection::{Connection, Destination};
use crate::network::{ChosenRemote, NamedBy};
use crate::state::AppState;

/// Com'è andato l'invio di un tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TagPushOutcome {
    Done {
        /// Nome del remoto.
        remote: String,
    },
    UpToDate {
        remote: String,
    },
    /// Nel remoto c'è un tag diverso con lo stesso nome. Altri possono averlo già, e quindi resta.
    Taken {
        remote: String,
    },
    /// Non è stato inviato nulla: prima l'utente deve vedere a quali indirizzi invia quel remoto.
    Unconfirmed {
        remote: Remote,
    },
    Rejected {
        output: String,
    },
    Refused {
        output: String,
    },
}

/// Senza un nome, al remoto a cui invia il branch corrente.
pub async fn push_tag(
    state: &AppState,
    id: &RepositoryId,
    remote: Option<&str>,
    name: &ReferenceName,
    operation: &'static str,
) -> Result<TagPushOutcome, OperationError> {
    let (remote, _) = usual_remote(state, id, remote).await?;
    let named_by = NamedBy::Settings;
    let connection = match Connection::open(state, id, &remote, named_by, operation).await? {
        Destination::Open(connection) => connection,
        Destination::Unconfirmed(remote) => return Ok(TagPushOutcome::Unconfirmed { remote }),
    };
    let network = connection.network();
    let (git, layout) = (network.git().reader(), network.layout());
    let tag = NamedReference::read_listed(git, layout, NamedReference::tag(name)).await?;
    let push = Push::tag(&tag).ok_or_else(|| missing(name))?;
    let answer = connection.push(&push).await?;
    if matches!(answer, PushAnswer::Sent(_) | PushAnswer::UpToDate) {
        connection.remember_use().await;
    }
    Ok(match answer {
        PushAnswer::Sent(_) => TagPushOutcome::Done { remote },
        PushAnswer::UpToDate => TagPushOutcome::UpToDate { remote },
        PushAnswer::Behind | PushAnswer::Changed => TagPushOutcome::Taken { remote },
        PushAnswer::Rejected { output } => TagPushOutcome::Rejected { output },
        PushAnswer::Refused { output } => TagPushOutcome::Refused { output },
    })
}

pub(super) fn missing(name: &ReferenceName) -> OperationError {
    let detail = format!("there is no tag named {name}");
    OperationError::new(ErrorCode::FilesChanged, detail)
}

/// Nome del remoto indicato, o di quello a cui invia il branch corrente, e chi lo ha detto.
pub async fn usual_remote(
    state: &AppState,
    id: &RepositoryId,
    name: Option<&str>,
) -> Result<(String, NamedBy), OperationError> {
    let remote = ChosenRemote::find_for_sending(state, id, name).await?;
    let named_by = match name {
        Some(_) => NamedBy::User,
        None => NamedBy::Settings,
    };
    Ok((remote.name().to_owned(), named_by))
}
