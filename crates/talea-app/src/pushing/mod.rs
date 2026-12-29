//! Push: invia i commit di un branch a un remoto. Non si può annullare: possono essere già sul computer di altri.

mod connection;
mod deleting;
mod tags;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{
    CommitId, ErrorCode, Head, OperationError, Remote, RemoteDifference, RemotePlace, RepositoryId,
    RepositoryLayout, Risk,
};
use talea_git::{
    Git, NamedReference, Push, PushDestination, keeps_receiving_elsewhere, read_destination,
    read_head, read_remotes,
};

pub use self::connection::Sending;
use self::connection::{Connection, Destination, read_difference};
pub use self::deleting::{DeletedBranch, RemoteDeletion, delete_branch, delete_tag, read_deleted};
pub use self::tags::{TagPushOutcome, push_tag};
use crate::network::NamedBy;
use crate::state::AppState;

/// Com'è andato l'invio di un branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PushOutcome {
    Done {
        to: RemotePlace,
        /// Manca se nel remoto il branch non c'era, o se è stato sostituito.
        commits: Option<u64>,
        /// Tag arrivati insieme ai commit.
        tags: usize,
    },
    /// Nel remoto c'era già tutto.
    UpToDate { to: RemotePlace },
    /// Non è stato inviato nulla: nel remoto ci sono dei commit che si perderebbero.
    Behind { difference: RemoteDifference },
    /// Non è stato inviato nulla: prima l'utente decide dove.
    Undecided { choice: UndecidedPlace },
    /// Non è stato inviato nulla: prima l'utente deve vedere a quali indirizzi invia quel remoto.
    Unconfirmed { remote: Remote },
    /// Il server non lo permette. Può essere solo per un tag, inviato insieme ai commit.
    Rejected { output: String },
    /// Un hook di questo repository ha fermato tutto prima di inviare.
    Refused { output: String },
}

/// Un branch mai inviato, o che ne segue uno con un altro nome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct UndecidedPlace {
    pub branch: String,
    /// Da dove riceve, se si chiama in un altro modo.
    pub followed: Option<RemotePlace>,
    /// Nomi dei remoti fra cui scegliere.
    pub remotes: Vec<String>,
    /// Quello proposto.
    pub remote: Option<String>,
}

/// Invia il branch corrente dove va di solito.
pub async fn push_branch(
    state: &AppState,
    id: &RepositoryId,
    with_tags: bool,
    operation: &'static str,
) -> Result<PushOutcome, OperationError> {
    let (branch, to) = match find_place(state, id).await? {
        Place::Known { branch, to } => (branch, to),
        Place::Undecided(choice) => return Ok(PushOutcome::Undecided { choice }),
    };
    let push = Push::branch(&branch, &to.name).with_tags(with_tags);
    let named_by = NamedBy::Settings;
    match Connection::open(state, id, &to.remote, named_by, operation).await? {
        Destination::Open(connection) => connection.send(Sending { branch, to }, push).await,
        Destination::Unconfirmed(remote) => Ok(PushOutcome::Unconfirmed { remote }),
    }
}

/// Invia il branch corrente dove dice l'utente, e lo ricorda per le volte dopo.
pub async fn publish(
    state: &AppState,
    id: &RepositoryId,
    to: RemotePlace,
    operation: &'static str,
) -> Result<PushOutcome, OperationError> {
    let repository = state.repository(id).await?;
    let (git, layout) = (state.git().await?, repository.layout());
    let reading = async {
        let branch = find_branch(git, layout).await?;
        let keeps = keeps_receiving_elsewhere(git, layout, &branch, &to.remote).await?;
        Ok::<_, OperationError>((branch, keeps))
    };
    let (branch, keeps) = repository.queue().run(Risk::Read, reading).await?;
    let push = Push::branch(&branch, &to.name).followed(!keeps);
    let named_by = NamedBy::Settings;
    let connection = match Connection::open(state, id, &to.remote, named_by, operation).await? {
        Destination::Open(connection) => connection,
        Destination::Unconfirmed(remote) => return Ok(PushOutcome::Unconfirmed { remote }),
    };
    let sending = Sending { branch, to };
    let outcome = connection.send(sending.clone(), push).await?;
    if matches!(
        outcome,
        PushOutcome::Done { .. } | PushOutcome::UpToDate { .. }
    ) {
        connection.remember(&sending).await;
    }
    Ok(outcome)
}

/// Mette un branch al posto di ciò che c'è nel remoto, se è ancora il commit che ha visto l'utente.
pub async fn overwrite(
    state: &AppState,
    id: &RepositoryId,
    sending: Sending,
    seen: CommitId,
    operation: &'static str,
) -> Result<PushOutcome, OperationError> {
    let push = Push::branch(&sending.branch, &sending.to.name).replacing(seen);
    let named_by = NamedBy::Settings;
    match Connection::open(state, id, &sending.to.remote, named_by, operation).await? {
        Destination::Open(connection) => connection.send(sending, push).await,
        Destination::Unconfirmed(remote) => Ok(PushOutcome::Unconfirmed { remote }),
    }
}

/// Che cosa andrebbe perso mettendo il branch corrente al posto di quello del remoto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OverwriteForecast {
    Ready {
        difference: RemoteDifference,
    },
    /// Nel remoto non c'è nulla, per quanto se ne sa: basta inviare.
    NothingThere,
    Undecided {
        choice: UndecidedPlace,
    },
}

/// Lo dice secondo l'ultima volta che si è scaricato: se da allora è cambiato qualcosa, l'invio si ferma.
pub async fn read_overwritten(
    state: &AppState,
    id: &RepositoryId,
) -> Result<OverwriteForecast, OperationError> {
    let (branch, to) = match find_place(state, id).await? {
        Place::Known { branch, to } => (branch, to),
        Place::Undecided(choice) => return Ok(OverwriteForecast::Undecided { choice }),
    };
    let repository = state.repository(id).await?;
    let (git, layout) = (state.git().await?, repository.layout());
    let known = format!("refs/remotes/{}/{}", to.remote, to.name);
    let reading = async {
        let known = NamedReference::read_listed(git, layout, known).await?;
        let Some(commit) = known.commit() else {
            return Ok(OverwriteForecast::NothingThere);
        };
        let sending = Sending { branch, to };
        let difference = read_difference(git, layout, sending, commit).await?;
        Ok(OverwriteForecast::Ready { difference })
    };
    repository.queue().run(Risk::Read, reading).await
}

/// Dove va il branch corrente.
enum Place {
    Known { branch: String, to: RemotePlace },
    Undecided(UndecidedPlace),
}

async fn find_place(state: &AppState, id: &RepositoryId) -> Result<Place, OperationError> {
    let repository = state.repository(id).await?;
    let (git, layout) = (state.git().await?, repository.layout());
    let reading = async {
        let branch = find_branch(git, layout).await?;
        let destination = read_destination(git, layout, &branch).await?;
        let (followed, remote) = match destination {
            PushDestination::Known(to) => return Ok(Place::Known { branch, to }),
            PushDestination::Undecided { followed, remote } => (followed, remote),
        };
        let known = read_remotes(git, layout).await?;
        let usual = known.for_sending().map(|remote| remote.name.clone());
        Ok::<_, OperationError>(Place::Undecided(UndecidedPlace {
            branch,
            followed,
            remote: remote.or(usual),
            remotes: known.all.into_iter().map(|remote| remote.name).collect(),
        }))
    };
    repository.queue().run(Risk::Read, reading).await
}

/// Il branch corrente, che deve avere almeno un commit.
async fn find_branch(git: &Git, layout: &RepositoryLayout) -> Result<String, OperationError> {
    match read_head(git, layout).await? {
        Head::Branch { name, .. } => Ok(name),
        Head::Unborn { name } => {
            let detail = format!("{name} has no commits yet");
            Err(OperationError::new(ErrorCode::NoCommits, detail))
        }
        Head::Detached { .. } => {
            let detail = "there is no current branch";
            Err(OperationError::new(ErrorCode::NotOnBranch, detail))
        }
    }
}
