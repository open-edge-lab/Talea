//! Inviare un tag.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{OperationError, ReferenceName, RepositoryId};
use talea_git::{Push, PushAnswer};

use super::connection::Connection;
use crate::network::ChosenRemote;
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
    let remote = usual_remote(state, id, remote).await?;
    let connection = Connection::open(state, id, &remote, operation).await?;
    Ok(match connection.push(&Push::tag(name)).await? {
        PushAnswer::Sent(_) => TagPushOutcome::Done { remote },
        PushAnswer::UpToDate => TagPushOutcome::UpToDate { remote },
        PushAnswer::Behind | PushAnswer::Changed => TagPushOutcome::Taken { remote },
        PushAnswer::Rejected { output } => TagPushOutcome::Rejected { output },
        PushAnswer::Refused { output } => TagPushOutcome::Refused { output },
    })
}

/// Nome del remoto indicato, o di quello a cui invia il branch corrente.
pub async fn usual_remote(
    state: &AppState,
    id: &RepositoryId,
    name: Option<&str>,
) -> Result<String, OperationError> {
    let remote = ChosenRemote::find_for_sending(state, id, name).await?;
    Ok(remote.name().to_owned())
}
